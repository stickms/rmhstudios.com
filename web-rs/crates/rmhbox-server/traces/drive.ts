/**
 * Records a minigame as the TypeScript handler plays it, for `src/replay.rs` to play again in Rust.
 *
 * `traces/<id>.ts` imports `record` and the handler, plays some games and writes `tests/traces/<id>.jsonl`:
 * `npx tsx web-rs/crates/rmhbox-server/traces/<id>.ts`. `Math.random`, `Date.now` and the timers are this file's own.
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

type Timer = { id: number; due: number; every: number | null; fn: () => void };
let now = 1_700_000_000_000;
let timers: Timer[] = [];
let ids = 0;
let seed = 1;

/** mulberry32, as `rmhbox_rules::rng`. */
Math.random = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
Date.now = () => now;
const add = (fn: () => void, ms: number, every: boolean) => {
  const delay = Math.max(0, ms || 0);
  const timer = { id: ++ids, due: now + delay, every: every ? Math.max(1, delay) : null, fn };
  timers.push(timer);
  return timer.id;
};
const clear = (id: unknown) => {
  timers = timers.filter((t) => t.id !== id);
};
Object.assign(globalThis, {
  setTimeout: (fn: () => void, ms = 0) => add(fn, ms, false),
  setInterval: (fn: () => void, ms = 0) => add(fn, ms, true),
  clearTimeout: clear,
  clearInterval: clear,
});

/** Lets a script's stub say something at the moment the handler calls it (a request). */
export let note: (entry: Record<string, unknown>) => void = () => {};

/** Lets promises the handler left run. */
const settle = async () => {
  for (let i = 0; i < 50; i++) await Promise.resolve();
};

export interface Game {
  /** Everything said so far in the present step; a script may look at it to choose what to do next. */
  said: any[];
  /** Everything said in the whole game. */
  all: any[];
  now: () => number;
  handler: any;
  finished: () => boolean;
  /** Each moves the clock forward by `after` ms first, running what falls due. */
  input: (user: string, action: string, data: unknown, after?: number) => Promise<void>;
  vote: (user: string, data: unknown, after?: number) => Promise<void>;
  wait: (ms: number) => Promise<void>;
  op: (op: 'skip' | 'pause' | 'resume' | 'forceEnd', after?: number) => Promise<void>;
  member: (op: 'disconnect' | 'reconnect' | 'join', user: string, after?: number) => Promise<void>;
  state: (user: string | null) => Promise<void>;
  /** What the oldest request not yet answered was told; `resolve` hands the TypeScript its answer. */
  answer: (data: unknown, resolve: () => void, after?: number) => Promise<void>;
  results: () => Promise<void>;
  /** A pick for the script itself, apart from the handler's draws. */
  pick: <T>(list: T[]) => T;
  chance: (p: number) => boolean;
}

export interface Plan {
  game: string;
  Handler: new (context: any) => any;
  players: string[];
  settings?: Record<string, boolean | number | string>;
  seed: number;
  priorGames?: number;
  play: (game: Game) => Promise<void>;
}

async function one(plan: Plan): Promise<string[]> {
  now = 1_700_000_000_000;
  timers = [];
  seed = plan.seed;
  let script = plan.seed * 7919 + 13;
  const own = () => (script = (script * 48271) % 2147483647) / 2147483647;
  const config = {
    game: plan.game,
    seed: plan.seed,
    start: now,
    players: plan.players,
    host: plan.players[0],
    settings: plan.settings ?? {},
    priorGames: plan.priorGames ?? 0,
  };
  const lines = [JSON.stringify(config)];
  let said: any[] = [];
  const all: any[] = [];
  let done = false;
  const say = (entry: Record<string, unknown>) => {
    // Through JSON at once: the handler goes on changing what it sent.
    const copy = JSON.parse(JSON.stringify({ at: now, ...entry }));
    said.push(copy);
    all.push(copy);
  };
  note = say;
  const member = (id: string) => ({
    userId: id,
    userName: id.toUpperCase(),
    avatarUrl: null,
    socketId: id,
    isConnected: true,
    isReady: true,
    isAway: false,
    score: 0,
    roundScore: 0,
    joinedAt: now,
    lastSeenAt: now,
    role: 'player' as const,
  });
  const players = new Map(plan.players.map((id) => [id, member(id)]));
  const send = (to: string) => (event: string, data: unknown) => say({ to, event, data });
  const context = {
    lobbyId: 'TRACE1',
    players,
    settings: {
      isPublic: false,
      maxPlayers: 8,
      maxSpectators: 20,
      allowMidGameJoin: true,
      allowSpectatorPromotion: true,
      autoStartThreshold: null,
      gameDurationOverride: null,
    },
    priorGamesOfThisMinigame: config.priorGames,
    gameSettings: config.settings,
    getHostId: () => config.host,
    broadcastToLobby: send('lobby'),
    broadcastToPlayers: send('players'),
    broadcastAction: (action: { type: string; payload?: unknown }) =>
      say({ action: action.type, payload: action.payload ?? null }),
    sendToPlayer: (user: string, event: string, data: unknown) => say({ to: `player:${user}`, event, data }),
    /** For a script that stands in for a read the handler makes: Rust's `Cx::request` is in the trace too. */
    recordRequest: (request: string) => say({ request }),
    sendToSpectators: send('spectators'),
    sendToSpectatorFollowers: (user: string, event: string, data: unknown) =>
      say({ to: `followers:${user}`, event, data }),
    onComplete: () => {
      done = true;
      say({ finish: true });
    },
    onError: (error: Error) => {
      throw error;
    },
  };
  const handler = new plan.Handler(context);
  const flush = (step: unknown) => {
    lines.push(JSON.stringify({ step, said }));
    said = [];
    game.said = said;
  };
  const advance = async (until: number) => {
    for (let n = 0; n < 10_000; n++) {
      const due = timers.filter((t) => t.due <= until).sort((a, b) => a.due - b.due || a.id - b.id)[0];
      if (!due) break;
      now = Math.max(now, due.due);
      if (due.every) due.due += due.every;
      else clear(due.id);
      due.fn();
      await settle();
    }
    now = Math.max(now, until);
  };
  const step = async (body: Record<string, unknown>, after: number, run: () => void) => {
    const at = now + after;
    await advance(at);
    run();
    await settle();
    // An answered fetch is taken apart behind zero-length waits.
    if (body.op === 'answer') await advance(at);
    flush({ ...body, at });
  };
  const game: Game = {
    said,
    all,
    handler,
    now: () => now,
    finished: () => done,
    input: (user, action, data, after = 500) =>
      step({ op: 'input', user, action, data }, after, () => handler.handleInput(user, action, structuredClone(data))),
    vote: (user, data, after = 500) =>
      step({ op: 'vote', user, data }, after, () => handler.handleAudienceVote(user, structuredClone(data))),
    wait: (ms) => step({ op: 'wait' }, ms, () => {}),
    op: (op, after = 500) =>
      step({ op }, after, () => {
        if (op === 'skip') handler.handleHostSkip();
        else if (op === 'pause') handler.pausePhaseTimer();
        else if (op === 'resume') handler.resumePhaseTimer();
        else handler.forceEnd('host');
      }),
    member: (op, user, after = 500) =>
      step({ op, user }, after, () => {
        if (op === 'join') {
          players.set(user, member(user));
          handler.handlePlayerJoin(user);
        } else {
          players.get(user)!.isConnected = op === 'reconnect';
          if (op === 'disconnect') handler.handlePlayerDisconnect(user);
          else handler.handlePlayerReconnect(user);
        }
      }),
    answer: (data, resolve, after = 10) => step({ op: 'answer', data }, after, resolve),
    state: (user) =>
      step({ op: 'state', user }, 0, () =>
        say({
          to: 'lobby',
          event: 'state',
          data: user ? handler.getStateForPlayer(user) : handler.getStateForSpectator(),
        }),
      ),
    results: () =>
      step({ op: 'results' }, 0, () => say({ to: 'lobby', event: 'results', data: handler.computeResults() })),
    pick: (list) => list[Math.floor(own() * list.length)],
    chance: (p) => own() < p,
  };
  handler.start();
  await settle();
  flush(null);
  await plan.play(game);
  return lines;
}

/** Plays the plans and writes the file the Rust test reads. */
export async function record(id: string, plans: Plan[]) {
  const lines: string[] = [];
  for (const plan of plans) lines.push(...(await one(plan)));
  const file = join(import.meta.dirname, '../tests/traces', `${id}.jsonl`);
  writeFileSync(file, lines.join('\n') + '\n');
  console.log(`${file}: ${plans.length} games, ${lines.length - plans.length} steps`);
  process.exit(0);
}
