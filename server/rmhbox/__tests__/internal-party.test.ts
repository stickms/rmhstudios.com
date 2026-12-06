/**
 * Sprint 17 13: the RMHBox process's internal party endpoints (`internal-party.ts`) and the lobby it makes
 * (`LobbyManager.createPartyLobby` / `releasePartyLobby` / the ticket gate on join).
 *
 * The handler is mounted on a real HTTP server on an ephemeral port, so the status codes, the secret check that comes
 * before the body is read, and the JSON bodies are the real ones. The lobby manager is the real one with a fake `io`;
 * sockets are fakes that register their handlers, so a join goes through the same zod schema the hub uses. The Prisma
 * client is a schema-checked fake.
 */
import { createServer, type Server as HttpServer } from 'http';
import type { AddressInfo } from 'net';
import { readFileSync } from 'node:fs';
import { join as joinPath } from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => {
  // Read when party-contract is first imported: set before any import runs.
  process.env.PARTY_TICKET_SECRET = 'test-ticket-secret-1';
  return {
    bannedIds: new Set<string>(),
    findManyCalls: [] as unknown[],
    failBanRead: false,
  };
});

vi.mock('../prisma-client', async () => {
  const { shapeChecked } = await import('../../../lib/db/query-shape');
  const client = shapeChecked({
    user: {
      findMany: async (args: { where: { id: { in: string[] } } }) => {
        h.findManyCalls.push(args);
        if (h.failBanRead) throw new Error('db down');
        return args.where.id.in.filter((id) => h.bannedIds.has(id)).map((id) => ({ id }));
      },
    },
  });
  return { getPrismaClient: () => client, disconnectPrisma: async () => undefined };
});

import { assertJsonSafe } from '../../../lib/db/query-shape';
import { createInternalPartyHandler, findBannedMembers } from '../internal-party';
import { LobbyManager } from '../lobby-manager';
import { mintPartyTicket, PARTY_ROOM_GRACE_MS } from '../../socket-server/party-contract';
import {
  INTERNAL_PARTY_LOBBY_PATH,
  INTERNAL_PARTY_PREFIX,
  INTERNAL_PARTY_REAP_PATH,
  INTERNAL_SECRET_HEADER,
} from '../../../lib/rmhbox/party-lobby';
import { C2S, S2C } from '../../../lib/rmhbox/events';
import { resetRateLimits } from '../rate-limit';

const SECRET = 'test-internal-secret-1';

// ─── Harness ─────────────────────────────────────────────────────────────────

type Handler = (payload?: unknown) => unknown;

class FakeSocket {
  handlers = new Map<string, Handler>();
  emitted: Array<{ ev: string; data: unknown }> = [];
  rooms = new Set<string>();
  data: { userId: string; userName: string; avatarUrl: null };
  constructor(
    public id: string,
    userId: string,
  ) {
    this.data = { userId, userName: `name-${userId}`, avatarUrl: null };
  }
  on(ev: string, fn: Handler) {
    this.handlers.set(ev, fn);
  }
  emit(ev: string, data?: unknown) {
    this.emitted.push({ ev, data });
  }
  join(room: string) {
    this.rooms.add(room);
  }
  leave(room: string) {
    this.rooms.delete(room);
  }
  fire(ev: string, payload?: unknown) {
    return this.handlers.get(ev)?.(payload);
  }
  errors(): Array<{ code: string }> {
    return this.emitted.filter((e) => e.ev === S2C.ERROR).map((e) => e.data as { code: string });
  }
  got(ev: string): boolean {
    return this.emitted.some((e) => e.ev === ev);
  }
}

function makeManager() {
  const io = {
    to: () => ({ emit: () => undefined }),
    sockets: { sockets: new Map() },
  };
  return new LobbyManager(io as never);
}

let socketCounter = 0;
function connect(manager: LobbyManager, userId: string): FakeSocket {
  const socket = new FakeSocket(`sock-${++socketCounter}`, userId);
  manager.handleConnection(socket as never);
  return socket;
}

let manager: LobbyManager;
let server: HttpServer;
let base = '';
let secret: string | undefined = SECRET;

beforeAll(async () => {
  manager = makeManager();
  const handle = createInternalPartyHandler({
    // The manager is replaced per test, so the handler reaches it through these two calls.
    lobbyManager: {
      createPartyLobby: (input) => manager.createPartyLobby(input),
      releasePartyLobby: (id) => manager.releasePartyLobby(id),
    },
    secret: () => secret,
    findBanned: (ids) => findBannedMembers(ids),
  });
  server = createServer((req, res) => {
    if (handle(req, res)) return;
    res.writeHead(404);
    res.end();
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});

afterAll(async () => {
  await new Promise<void>((resolve) => server.close(() => resolve()));
});

beforeEach(() => {
  manager = makeManager();
  secret = SECRET;
  h.bannedIds = new Set();
  h.findManyCalls = [];
  h.failBanRead = false;
  resetRateLimits();
});

afterEach(() => {
  vi.useRealTimers();
  // The manager holds one unref'd reservation timer per party lobby; nothing here waits on them.
});

async function post(path: string, body: unknown, headers: Record<string, string> = {}) {
  const res = await fetch(`${base}${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...headers },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  });
  const json = (await res.json().catch(() => null)) as Record<string, unknown> | null;
  if (json) assertJsonSafe(json);
  return { status: res.status, json };
}

const authed = { [INTERNAL_SECRET_HEADER]: SECRET };

const member = (userId: string) => ({ userId, name: `name-${userId}` });

async function makeLobby(userIds: string[] = ['lead', 'm1', 'm2']): Promise<string> {
  const res = await post(
    INTERNAL_PARTY_LOBBY_PATH,
    { leader: member(userIds[0]!), members: userIds.map(member) },
    authed,
  );
  expect(res.status).toBe(200);
  return res.json!.roomId as string;
}

function ticketFor(userId: string, roomId: string, game = 'rmhbox'): string {
  return mintPartyTicket({ partyId: 'pty_test', userId, game, roomId });
}

function join(socket: FakeSocket, roomId: string, partyTicket?: string) {
  socket.fire(C2S.LOBBY_JOIN, { lobbyId: roomId, ...(partyTicket ? { partyTicket } : {}) });
}

// ─── The secret ──────────────────────────────────────────────────────────────

describe('internal party endpoints: the secret', () => {
  it('answers 401 without the secret header, before reading or acting on the body', async () => {
    const spy = vi.spyOn(manager, 'createPartyLobby');
    // A body that would be a 400 if it were read: the 401 proves it was not.
    const res = await post(INTERNAL_PARTY_LOBBY_PATH, 'not json at all');
    expect(res.status).toBe(401);
    expect(spy).not.toHaveBeenCalled();
    expect(h.findManyCalls).toHaveLength(0);
    const reap = await post(INTERNAL_PARTY_REAP_PATH, { roomId: 'ABCDEF' });
    expect(reap.status).toBe(401);
  });

  it('answers 401 for a wrong secret', async () => {
    const res = await post(
      INTERNAL_PARTY_LOBBY_PATH,
      { leader: member('lead'), members: [member('lead')] },
      { [INTERNAL_SECRET_HEADER]: 'test-wrong-secret' },
    );
    expect(res.status).toBe(401);
    expect(manager.getLobbies().size).toBe(0);
  });

  it('answers 503 when INTERNAL_API_SECRET is unset, whatever the caller sends', async () => {
    secret = undefined;
    const res = await post(INTERNAL_PARTY_LOBBY_PATH, { leader: member('lead'), members: [member('lead')] }, authed);
    expect(res.status).toBe(503);
    expect(manager.getLobbies().size).toBe(0);
  });

  it('keeps the routes under /internal/, never under the published /rmhbox-ws/ prefix', () => {
    expect(INTERNAL_PARTY_LOBBY_PATH.startsWith(INTERNAL_PARTY_PREFIX)).toBe(true);
    expect(INTERNAL_PARTY_REAP_PATH.startsWith(INTERNAL_PARTY_PREFIX)).toBe(true);
    expect(INTERNAL_PARTY_LOBBY_PATH.startsWith('/rmhbox-ws')).toBe(false);
    expect(INTERNAL_PARTY_REAP_PATH.startsWith('/rmhbox-ws')).toBe(false);
    // Apache publishes only /rmhbox-ws/health and /rmhbox-ws/: nothing there proxies /internal/.
    const conf = readFileSync(joinPath(__dirname, '../../../deploy/apache/rmhstudios.conf'), 'utf8');
    expect(conf).not.toMatch(/\/internal\//);
  });

  it('is not a handler for any other URL', () => {
    const handle = createInternalPartyHandler({
      lobbyManager: manager,
      findBanned: async () => new Set(),
    });
    expect(handle({ url: '/health', method: 'GET', headers: {} } as never, {} as never)).toBe(false);
  });

  it('refuses a method other than POST (after the secret)', async () => {
    const res = await fetch(`${base}${INTERNAL_PARTY_LOBBY_PATH}`, { method: 'GET', headers: authed });
    expect(res.status).toBe(405);
  });
});

// ─── Making the lobby ────────────────────────────────────────────────────────

describe('POST /internal/party-lobby', () => {
  it('makes a private lobby with the leader as host and a seat held for every member', async () => {
    const res = await post(
      INTERNAL_PARTY_LOBBY_PATH,
      { leader: member('lead'), members: [member('lead'), member('m1'), member('m2')] },
      authed,
    );
    expect(res.status).toBe(200);
    expect(res.json).toEqual({ roomId: expect.stringMatching(/^[A-Z2-9]{6}$/), refused: [] });

    const lobby = manager.getLobby(res.json!.roomId as string)!;
    expect(lobby.settings.isPublic).toBe(false);
    expect(lobby.hostUserId).toBe('lead');
    expect(lobby.players.get('lead')?.role).toBe('player');
    expect([...lobby.partyReservation!.seats.keys()].sort()).toEqual(['lead', 'm1', 'm2']);
    expect(lobby.partyReservation!.expiresAt - Date.now()).toBeLessThanOrEqual(PARTY_ROOM_GRACE_MS);
  });

  it('holds a seat for each member and lets the whole party land in one lobby with the leader as host', async () => {
    const roomId = await makeLobby(['lead', 'm1', 'm2', 'm3', 'm4']);
    const lead = connect(manager, 'lead');
    // The leader's own connection finds the lobby they were seated in when it was made.
    manager.getLobby(roomId)!.players.get('lead')!.isConnected = true;
    join(lead, roomId, ticketFor('lead', roomId));
    for (const id of ['m1', 'm2', 'm3', 'm4']) {
      const s = connect(manager, id);
      join(s, roomId, ticketFor(id, roomId));
      expect(s.errors()).toEqual([]);
      expect(s.got(S2C.LOBBY_STATE_SNAPSHOT)).toBe(true);
    }
    const lobby = manager.getLobby(roomId)!;
    expect([...lobby.players.keys()].sort()).toEqual(['lead', 'm1', 'm2', 'm3', 'm4']);
    expect(lobby.hostUserId).toBe('lead');
    expect(lobby.settings.isPublic).toBe(false);
  });

  it('answers 400 for a body that is not a party and never creates a lobby', async () => {
    for (const body of [{}, { leader: member('lead') }, { leader: { userId: '' }, members: [] }, '{nope']) {
      const res = await post(INTERNAL_PARTY_LOBBY_PATH, body, authed);
      expect(res.status).toBe(400);
    }
    expect(manager.getLobbies().size).toBe(0);
  });

  it('refuses a party larger than a lobby', async () => {
    const members = Array.from({ length: 9 }, (_, i) => member(`u${i}`));
    const res = await post(INTERNAL_PARTY_LOBBY_PATH, { leader: members[0], members }, authed);
    expect(res.status).toBe(400);
  });

  it('answers 409 when the leader is already in a lobby, and leaves nothing behind', async () => {
    await makeLobby(['lead', 'm1']);
    const second = await post(INTERNAL_PARTY_LOBBY_PATH, { leader: member('lead'), members: [member('lead')] }, authed);
    expect(second.status).toBe(409);
    expect(manager.getLobbies().size).toBe(1);
  });

  it('never echoes a caught error into the response', async () => {
    h.failBanRead = true;
    const res = await post(INTERNAL_PARTY_LOBBY_PATH, { leader: member('lead'), members: [member('lead')] }, authed);
    expect(res.status).toBe(503);
    expect(JSON.stringify(res.json)).not.toContain('db down');
    expect(manager.getLobbies().size).toBe(0);
  });
});

// ─── Bans ────────────────────────────────────────────────────────────────────

describe('bans are re-checked on the RMHBox side', () => {
  it('refuses a banned member a seat, and keeps them out of the lobby', async () => {
    h.bannedIds = new Set(['m1']);
    const res = await post(
      INTERNAL_PARTY_LOBBY_PATH,
      { leader: member('lead'), members: [member('lead'), member('m1'), member('m2')] },
      authed,
    );
    expect(res.status).toBe(200);
    expect(res.json!.refused).toEqual(['m1']);
    const roomId = res.json!.roomId as string;
    expect([...manager.getLobby(roomId)!.partyReservation!.seats.keys()].sort()).toEqual(['lead', 'm2']);

    // Even with a genuine ticket for that lobby, the banned member is turned away.
    const banned = connect(manager, 'm1');
    join(banned, roomId, ticketFor('m1', roomId));
    expect(banned.errors()).toEqual([{ code: 'PARTY_SEAT_REFUSED', message: expect.any(String) }]);
    expect(manager.getLobby(roomId)!.players.has('m1')).toBe(false);

    const ok = connect(manager, 'm2');
    join(ok, roomId, ticketFor('m2', roomId));
    expect(ok.errors()).toEqual([]);
  });

  it('refuses the whole lobby when the leader is banned', async () => {
    h.bannedIds = new Set(['lead']);
    const res = await post(INTERNAL_PARTY_LOBBY_PATH, { leader: member('lead'), members: [member('lead')] }, authed);
    expect(res.status).toBe(403);
    expect(manager.getLobbies().size).toBe(0);
  });

  it('reads bans with a bounded query on User.bannedUntil', async () => {
    await makeLobby(['lead', 'm1']);
    const args = h.findManyCalls[0] as { where: { id: { in: string[] }; bannedUntil: { gt: Date } }; take: number };
    expect(args.where.id.in.sort()).toEqual(['lead', 'm1']);
    expect(args.where.bannedUntil.gt).toBeInstanceOf(Date);
    expect(args.take).toBe(2);
  });
});

// ─── Tickets ─────────────────────────────────────────────────────────────────

describe('the ticket gate on join', () => {
  it('refuses a member with no ticket, and leaves the seat held', async () => {
    const roomId = await makeLobby();
    const s = connect(manager, 'm1');
    join(s, roomId);
    expect(s.errors()).toHaveLength(1);
    expect(manager.getLobby(roomId)!.partyReservation!.seats.get('m1')!.claimed).toBe(false);
    expect(manager.getLobby(roomId)!.players.has('m1')).toBe(false);
  });

  it('refuses a ticket minted for another lobby', async () => {
    const a = await makeLobby(['lead', 'm1']);
    const b = await makeLobby(['lead2', 'm1']);
    const s = connect(manager, 'm1');
    join(s, a, ticketFor('m1', b));
    expect(s.errors()).toHaveLength(1);
    expect(manager.getLobby(a)!.players.has('m1')).toBe(false);
    // The right ticket still works afterwards: the refusal spent nothing.
    join(s, a, ticketFor('m1', a));
    expect(manager.getLobby(a)!.players.has('m1')).toBe(true);
  });

  it('refuses a ticket for another member, another game, a forged signature and an expired one', async () => {
    const roomId = await makeLobby();
    const s = connect(manager, 'm1');
    join(s, roomId, ticketFor('m2', roomId));
    join(s, roomId, ticketFor('m1', roomId, 'laundry-sort'));
    join(s, roomId, `${ticketFor('m1', roomId).split('.')[0]}.forged`);
    vi.useFakeTimers();
    const old = ticketFor('m1', roomId);
    vi.setSystemTime(Date.now() + 120_000);
    join(s, roomId, old);
    vi.useRealTimers();
    expect(s.errors()).toHaveLength(4);
    expect(manager.getLobby(roomId)!.players.has('m1')).toBe(false);
  });

  it('refuses a replayed ticket', async () => {
    const roomId = await makeLobby();
    const token = ticketFor('m1', roomId);
    const first = connect(manager, 'm1');
    join(first, roomId, token);
    expect(first.errors()).toEqual([]);
    expect(manager.getLobby(roomId)!.players.has('m1')).toBe(true);

    // They leave, then the same ticket is presented again (by them or by anyone who copied it).
    first.fire(C2S.LOBBY_LEAVE, { lobbyId: roomId });
    expect(manager.getLobby(roomId)!.players.has('m1')).toBe(false);
    const again = connect(manager, 'm1');
    join(again, roomId, token);
    expect(again.errors()).toHaveLength(1);
    expect(manager.getLobby(roomId)!.players.has('m1')).toBe(false);
  });

  it("treats a member's reload as a rejoin, not a replay", async () => {
    const roomId = await makeLobby();
    const token = ticketFor('m1', roomId);
    const first = connect(manager, 'm1');
    join(first, roomId, token);
    const reload = connect(manager, 'm1');
    join(reload, roomId, token);
    expect(reload.errors()).toEqual([]);
    expect(reload.got(S2C.LOBBY_STATE_SNAPSHOT)).toBe(true);
  });

  it('does not let a stranger into a seat the party is holding, but lets them into one nobody holds', async () => {
    const roomId = await makeLobby(['lead', 'm1']);
    const lobby = manager.getLobby(roomId)!;
    lobby.settings.maxPlayers = 3; // leader + one held seat + one free seat
    const a = connect(manager, 'stranger-a');
    join(a, roomId);
    expect(a.errors()).toEqual([]);
    const b = connect(manager, 'stranger-b');
    join(b, roomId);
    expect(b.errors()).toEqual([{ code: 'LOBBY_FULL', message: expect.any(String) }]);
  });

  it('keeps the ticket out of the lobby snapshot and the logs it sends', async () => {
    const roomId = await makeLobby();
    const token = ticketFor('m1', roomId);
    const s = connect(manager, 'm1');
    join(s, roomId, token);
    expect(JSON.stringify(s.emitted)).not.toContain(token);
  });
});

// ─── Reaping ─────────────────────────────────────────────────────────────────

describe('POST /internal/party-lobby/reap', () => {
  it('removes a lobby nobody took a seat in, and is idempotent', async () => {
    const roomId = await makeLobby();
    const first = await post(INTERNAL_PARTY_REAP_PATH, { roomId }, authed);
    expect(first.json).toEqual({ outcome: 'removed' });
    expect(manager.getLobby(roomId)).toBeUndefined();
    const second = await post(INTERNAL_PARTY_REAP_PATH, { roomId }, authed);
    expect(second.status).toBe(200);
    expect(second.json).toEqual({ outcome: 'missing' });
  });

  it('never removes a lobby with a player in it, and releases the seats nobody took', async () => {
    const roomId = await makeLobby();
    const m1 = connect(manager, 'm1');
    join(m1, roomId, ticketFor('m1', roomId));
    const res = await post(INTERNAL_PARTY_REAP_PATH, { roomId }, authed);
    expect(res.json).toEqual({ outcome: 'kept' });
    const lobby = manager.getLobby(roomId)!;
    expect(lobby).toBeDefined();
    expect(lobby.partyReservation).toBeUndefined();
    // The leader never came: the player who did is the host now.
    expect(lobby.players.has('lead')).toBe(false);
    expect(lobby.hostUserId).toBe('m1');
    // And a second call changes nothing.
    const again = await post(INTERNAL_PARTY_REAP_PATH, { roomId }, authed);
    expect(again.json).toEqual({ outcome: 'kept' });
    expect(manager.getLobby(roomId)).toBe(lobby);
  });

  it('leaves an ordinary lobby alone', async () => {
    const s = connect(manager, 'solo');
    s.fire(C2S.LOBBY_CREATE, {});
    const lobbyId = [...manager.getLobbies().keys()][0]!;
    expect(manager.releasePartyLobby(lobbyId)).toBe('kept');
    expect(manager.getLobby(lobbyId)).toBeDefined();
  });

  it('answers 400 for a malformed room id', async () => {
    const res = await post(INTERNAL_PARTY_REAP_PATH, { roomId: '../etc' }, authed);
    expect(res.status).toBe(400);
  });

  it('releases an unclaimed reservation on its own timer when the hub never calls', async () => {
    vi.useFakeTimers();
    const m = makeManager();
    const made = m.createPartyLobby({
      leader: member('lead'),
      seats: [member('lead'), member('m1')],
      graceMs: 1000,
    })!;
    expect(m.getLobby(made.lobbyId)).toBeDefined();
    vi.advanceTimersByTime(1001);
    expect(m.getLobby(made.lobbyId)).toBeUndefined();
  });

  it('is not swept by garbage collection while its window is open', async () => {
    vi.useFakeTimers();
    const m = makeManager();
    const made = m.createPartyLobby({ leader: member('lead'), seats: [member('lead')], graceMs: PARTY_ROOM_GRACE_MS })!;
    vi.setSystemTime(Date.now() + 4 * 60_000); // past the 2 minute empty timeout, inside the party window
    (m as unknown as { runGC(): void }).runGC();
    expect(m.getLobby(made.lobbyId)).toBeDefined();
  });
});

// ─── Query shape ─────────────────────────────────────────────────────────────

describe('findBannedMembers', () => {
  it('reads nothing for no members', async () => {
    expect((await findBannedMembers([])).size).toBe(0);
    expect(h.findManyCalls).toHaveLength(0);
  });
});
