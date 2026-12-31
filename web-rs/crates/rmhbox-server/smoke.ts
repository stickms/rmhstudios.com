/**
 * The Node server's own client against `rmh-box`, on a real database: the handshake's refusals, a lobby, a chat line,
 * a round of rhymes, the match and the board in Postgres, and a restart with durable lobbies.
 *
 * `. ~/.rmh/env; cargo build -p rmhbox-server` in web-rs/, then `npx tsx web-rs/crates/rmhbox-server/smoke.ts`.
 * DATABASE_URL must have the site's schema; REDIS_URL is used as the state plane.
 */
import { type ChildProcess, spawn } from 'node:child_process';
import { join } from 'node:path';
import { Client } from 'pg';
import { io, type Socket } from 'socket.io-client';
import { PROTOCOL_VERSION } from '../../../lib/shared/realtime/protocol';

const ROOT = join(import.meta.dirname, '../../..');
const PORT = 7699;
const URL = `http://127.0.0.1:${PORT}`;
const run = `smoke${Date.now().toString(36)}`;

const ok = (what: boolean, name: string) => {
  if (!what) throw new Error(`failed: ${name}`);
  console.log(`ok  ${name}`);
};

function start(): Promise<ChildProcess> {
  const child = spawn(join(ROOT, 'web-rs/target/debug/rmh-box'), [], {
    cwd: ROOT,
    env: {
      ...process.env,
      RMHBOX_PORT: String(PORT),
      RMHBOX_CORS_ORIGIN: 'http://localhost',
      RMHBOX_DURABLE_LOBBIES: '1',
      REDIS_STATE_URL: process.env.REDIS_URL,
    },
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  return new Promise((done, fail) => {
    child.stdout!.on('data', (chunk) => String(chunk).includes('server_started') && done(child));
    child.on('exit', (code) => fail(new Error(`rmh-box exited ${code}`)));
  });
}

type Heard = [string, any];
function client(auth: Record<string, unknown>) {
  const socket: Socket = io(URL, { path: '/rmhbox-ws/', auth, transports: ['websocket'], reconnection: false });
  const heard: Heard[] = [];
  socket.onAny((event, data) => heard.push([event, data]));
  /** The first message since `from` that passes. */
  const wait = async (event: string, test: (data: any) => boolean = () => true, from = 0): Promise<any> => {
    for (let i = 0; i < 1500; i++) {
      const found = heard.slice(from).find(([e, d]) => e === event && test(d));
      if (found) return found[1];
      await new Promise((r) => setTimeout(r, 10));
    }
    throw new Error(`never heard ${event}: ${JSON.stringify(heard.slice(from)).slice(0, 1500)}`);
  };
  return { socket, heard, wait };
}

const refused = (auth: Record<string, unknown>) =>
  new Promise<string>((done) => {
    const socket = io(URL, { path: '/rmhbox-ws/', auth, transports: ['websocket'], reconnection: false });
    socket.on('connect', () => done('connected'));
    socket.on('connect_error', (e) => done(e.message));
  });

const db = new Client({ connectionString: process.env.DATABASE_URL });
await db.connect();
const users = [`${run}a`, `${run}b`, `${run}c`];
for (const id of users) {
  await db.query(
    `INSERT INTO "user" ("id", "name", "email", "emailVerified", "createdAt", "updatedAt", "bannedUntil")
     VALUES ($1, $1, $1 || '@test.invalid', true, now(), now(), $2)`,
    [id, id.endsWith('c') ? new Date(Date.now() + 3_600_000) : null],
  );
  await db.query(
    `INSERT INTO "session" ("id", "userId", "token", "expiresAt", "updatedAt")
     VALUES ($1 || 's', $1, $1 || 't', (now() at time zone 'utc') + interval '1 hour', now())`,
    [id],
  );
}

let server = await start();
try {
  ok((await (await fetch(`${URL}/health`)).json()).status === 'ok', 'health');
  ok((await fetch(`${URL}/internal/metrics`)).status === 200, 'metrics');
  ok((await refused({})) === 'AUTH_REQUIRED', 'no token');
  ok((await refused({ token: 'nobody' })) === 'AUTH_FAILED', 'unknown token');
  ok((await refused({ token: `${run}ct` })) === 'AUTH_FAILED', 'banned member');
  ok((await refused({ token: `${run}at`, protocol: 'old' })) === 'protocol-outdated', 'old page');
  ok((await refused({ discordToken: 'abc' })) === 'AUTH_FAILED', 'no Discord application: refused');

  const a = client({ token: `${run}at`, protocol: PROTOCOL_VERSION });
  await a.wait('rmhbox:lobby:not_in_lobby');
  a.socket.emit('rmhbox:lobby:create', { settings: { isPublic: true } });
  const created = await a.wait('rmhbox:lobby:created');
  const lobbyId: string = created.lobbyId;
  ok(created.lobby.players[0].userName === `${run}a`, 'lobby created');
  const b = client({ token: `${run}bt` });
  await b.wait('rmhbox:lobby:not_in_lobby');
  b.socket.emit('rmhbox:lobby:browse', {});
  ok(
    (await b.wait('rmhbox:lobby:browse_result')).lobbies.some((l: any) => l.lobbyId === lobbyId),
    'browse',
  );
  b.socket.emit('rmhbox:lobby:join', { lobbyId });
  await b.wait('rmhbox:lobby:state_snapshot');
  b.socket.emit('rmhbox:lobby:chat', { lobbyId, content: 'hello <there>' });
  const chat = await a.wait('rmhbox:game:action', (d) => d.type === 'CHAT_MESSAGE' && d.payload.type === 'user');
  ok(chat.payload.content === 'hello there', 'chat');

  a.socket.emit('rmhbox:game:select', { lobbyId, minigameId: 'rhyme-time' });
  await a.wait('rmhbox:game:instructions');
  for (const state of ['PRELOADING', 'COUNTDOWN', 'PLAYING']) {
    a.socket.emit('rmhbox:game:force_skip', { lobbyId });
    await b.wait('rmhbox:game:action', (d) => d.type === 'STATE_CHANGED' && d.payload.state === state);
  }
  await b.wait('rmhbox:game:state_snapshot');
  ok(true, 'playing');
  a.socket.emit('rmhbox:game:force_end', { lobbyId });
  await b.wait('rmhbox:game:action', (d) => d.type === 'STATE_CHANGED' && d.payload.state === 'WAITING');

  // A whole game, to its end and into the database: the host presses on until the results.
  a.socket.emit('rmhbox:game:select', { lobbyId, minigameId: 'rhyme-time' });
  for (const state of ['PRELOADING', 'COUNTDOWN', 'PLAYING']) {
    const from = b.heard.length;
    a.socket.emit('rmhbox:game:force_skip', { lobbyId });
    await b.wait('rmhbox:game:action', (d) => d.type === 'STATE_CHANGED' && d.payload.state === state, from);
  }
  console.log('    waiting for a game of rhymes to play itself out…');
  let results: any;
  for (let i = 0; i < 40 && !results; i++) {
    results = await a.wait('rmhbox:game:round_results').catch(() => undefined);
  }
  ok(results?.rankings.length === 2, 'round results');
  let matches: any[] = [];
  for (let i = 0; i < 100 && matches.length === 0; i++) {
    await new Promise((r) => setTimeout(r, 50));
    ({ rows: matches } = await db.query(
      `SELECT m.*, (SELECT count(*) FROM "rmhbox_match_player" p WHERE p."matchId" = m."id")::int AS seats
       FROM "rmhbox_match" m WHERE "lobbyId" = $1`,
      [lobbyId],
    ));
  }
  await new Promise((r) => setTimeout(r, 300));
  const { rows: profiles } = await db.query(`SELECT * FROM "rmhbox_profile" WHERE "userId" LIKE $1 ORDER BY "userId"`, [
    `${run}%`,
  ]);
  ok(matches.length === 1 && matches[0].playerCount === 2, 'the match is stored');
  ok(profiles.length === 2 && profiles[0].totalGamesPlayed === 1, 'both profiles');
  ok(profiles[0].minigameStats['rhyme-time'].gamesPlayed === 1, 'minigame stats');
  a.socket.emit('rmhbox:leaderboard:fetch');
  const board = await a.wait('rmhbox:leaderboard:data');
  ok(board.metric === 'score' && board.entries.length > 0, 'leaderboard');

  const stopped = new Promise((r) => server.on('exit', r));
  server.kill('SIGTERM');
  ok((await stopped) === 0, 'clean shutdown');
  server = await start();
  const again = client({ token: `${run}bt` });
  const restored = await again.wait('rmhbox:lobby:state_snapshot');
  ok(restored.lobbyId === lobbyId && restored.state === 'WAITING', 'the lobby survives a restart');
  again.socket.emit('rmhbox:lobby:leave', { lobbyId });
  a.socket.close();
  b.socket.close();
  again.socket.close();
} finally {
  server.kill('SIGTERM');
  await db.query(`DELETE FROM "rmhbox_match" WHERE "results"::text LIKE $1`, [`%${run}%`]);
  await db.query(`DELETE FROM "user" WHERE "id" LIKE $1`, [`${run}%`]);
  await db.end();
}
process.exit(0);
