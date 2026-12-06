/**
 * Sprint 17 13: Dream Rift co-op in the party system (`registerPartyGame('dream-rift', …)`).
 *
 * A leader queues Dream Rift: the hub asks for a room for the party's two members, hands each a ticket, and each
 * member presents theirs (`dr:ticket`) to take the seat held for them. The leader is the host. A seat is taken once, by
 * its own member, with a ticket for this game and this room; the room is private (by code it does not exist), is
 * reclaimed if nobody comes, and is never removed from under a player. The Prisma client is schema-checked.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => {
  process.env.PARTY_TICKET_SECRET = 'test-ticket-secret-1';
  return { create: vi.fn() };
});

vi.mock('../../../../server/socket-server/prisma-client', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  const client = shapeChecked({ dreamRiftCoopRun: { create: (...args: unknown[]) => h.create(...args) } });
  return { getPrismaClient: () => client };
});
vi.mock('../../../../server/socket-server/rate-limit', () => ({ checkRateLimit: () => true }));

import { __resetDreamRiftLobbies, registerDreamRiftHandlers } from '../handlers';
import { C2S, S2C, type JoinedPayload, type LobbySnapshot, type StartPayload } from '../../engine/net/events';
import { mintPartyTicket, partyGames, type PartyMember } from '../../../../server/socket-server/party-contract';

type Handler = (payload?: unknown) => unknown;

class FakeSocket {
  handlers = new Map<string, Handler>();
  emitted: Array<{ ev: string; data: unknown }> = [];
  rooms = new Set<string>();
  nsp: { server: unknown };
  constructor(
    public id: string,
    public data: { userId?: string; userName?: string },
    server: unknown,
  ) {
    this.nsp = { server };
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
  to() {
    return { emit: () => undefined };
  }
  fire(ev: string, payload?: unknown) {
    return this.handlers.get(ev)?.(payload);
  }
  last<T>(ev: string): T | undefined {
    return [...this.emitted].reverse().find((e) => e.ev === ev)?.data as T | undefined;
  }
  errors(): string[] {
    return this.emitted.filter((e) => e.ev === S2C.ERROR).map((e) => (e.data as { message: string }).message);
  }
}

const sockets = new Map<string, FakeSocket>();
const io = {
  // A target is a socket id, or a room name every socket that joined it receives.
  to: (target: string) => ({
    emit: (ev: string, data?: unknown) => {
      const direct = sockets.get(target);
      if (direct) direct.emit(ev, data);
      else for (const s of sockets.values()) if (s.rooms.has(target)) s.emit(ev, data);
    },
  }),
  sockets: { sockets: { get: (id: string) => sockets.get(id) } },
};

function connect(id: string, userId: string): FakeSocket {
  const s = new FakeSocket(id, { userId, userName: `name-${userId}` }, io);
  sockets.set(id, s);
  registerDreamRiftHandlers(io as never, s as never);
  return s;
}

const party = () => partyGames.get('dream-rift')!;
const leaderAndMember: PartyMember[] = [
  { userId: 'mem', name: 'Mem' },
  { userId: 'lead', name: 'Lead', isLeader: true },
];

async function room(members: PartyMember[] = leaderAndMember): Promise<string> {
  return (await party().createRoomForParty(members)).roomId;
}

const ticket = (userId: string, roomId: string, game = 'dream-rift') =>
  mintPartyTicket({ partyId: 'pty_test', userId, game, roomId });

function present(socket: FakeSocket, token: string) {
  socket.fire(C2S.TICKET, { token });
}

beforeEach(() => {
  h.create.mockReset();
  h.create.mockResolvedValue({ id: 'run-1' });
});
afterEach(() => {
  __resetDreamRiftLobbies();
  sockets.clear();
  vi.useRealTimers();
});

describe('Dream Rift as a party game', () => {
  it('registers co-op for two with a ticket seat and a reclaim', () => {
    expect(party().maxPartySize).toBe(2);
    expect(typeof party().seatWithTicket).toBe('function');
    expect(typeof party().reapIfEmpty).toBe('function');
  });

  it('makes a private room with nobody in it', async () => {
    const roomId = await room();
    expect(roomId).toMatch(/^[A-Z0-9]{4,8}$/);
    const ref = await party().createRoomForParty([{ userId: 'x', isLeader: true }]);
    expect(ref.game).toBe('dream-rift');

    const stranger = connect('s-x', 'stranger');
    stranger.fire(C2S.BROWSE);
    expect(stranger.last<{ lobbies: unknown[] }>(S2C.BROWSE_RESULT)?.lobbies).toEqual([]);
    stranger.fire(C2S.QUICKPLAY);
    // Quickplay made the stranger their own room instead of joining the party's.
    expect(stranger.last<JoinedPayload>(S2C.JOINED)?.code).not.toBe(roomId);
  });

  it('is not joinable by code: only by ticket', async () => {
    const roomId = await room();
    const stranger = connect('s-x', 'stranger');
    stranger.fire(C2S.JOIN, { code: roomId });
    expect(stranger.errors()).toEqual(['Lobby not found.']);
    expect(stranger.last(S2C.JOINED)).toBeUndefined();
  });
});

describe('a party of two starts a co-op run together', () => {
  it('seats the leader as host and the member beside them, and the run starts for both', async () => {
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    const mem = connect('s-mem', 'mem');
    present(lead, ticket('lead', roomId));
    present(mem, ticket('mem', roomId));

    const leadJoin = lead.last<JoinedPayload>(S2C.JOINED)!;
    const memJoin = mem.last<JoinedPayload>(S2C.JOINED)!;
    expect(leadJoin.code).toBe(roomId);
    expect(memJoin.code).toBe(roomId);
    expect(leadJoin.yourSlot).toBe(0);
    expect(memJoin.yourSlot).toBe(1);

    const snapshot = mem.last<LobbySnapshot>(S2C.LOBBY)!;
    expect(snapshot.players.map((p) => [p.userId, p.isHost])).toEqual([
      ['lead', true],
      ['mem', false],
    ]);
    expect(snapshot.hostSocketId).toBe('s-lead');
    expect(snapshot.isPublic).toBe(false);

    mem.fire(C2S.READY, { ready: true });
    await lead.fire(C2S.START);
    const leadStart = lead.last<StartPayload>(S2C.START)!;
    const memStart = mem.last<StartPayload>(S2C.START)!;
    expect(leadStart.roster.map((r) => r.userId)).toEqual(['lead', 'mem']);
    expect(memStart.yourSlot).toBe(1);
    expect(leadStart.seed).toBe(memStart.seed);
    expect(leadStart.runId).toEqual(expect.any(String));
    expect(h.create).toHaveBeenCalledTimes(1);
    const data = (
      h.create.mock.calls[0]![0] as { data: { hostUserId: string; playerCount: number; memberIds: string[] } }
    ).data;
    expect(data.hostUserId).toBe('lead');
    expect(data.playerCount).toBe(2);
    // The accounts by slot: the leader in the first chair, the member in the second.
    expect(data.memberIds.slice(0, 2)).toEqual(['lead', 'mem']);
  });

  it('leaves the host chair to the leader when the member arrives first', async () => {
    const roomId = await room();
    const mem = connect('s-mem', 'mem');
    present(mem, ticket('mem', roomId));
    expect(mem.last<JoinedPayload>(S2C.JOINED)?.yourSlot).toBe(1);
    expect(mem.last<LobbySnapshot>(S2C.LOBBY)?.hostSocketId).toBe('');

    // The member cannot start a room they do not host.
    mem.fire(C2S.START);
    expect(mem.last(S2C.START)).toBeUndefined();

    const lead = connect('s-lead', 'lead');
    present(lead, ticket('lead', roomId));
    expect(lead.last<JoinedPayload>(S2C.JOINED)?.yourSlot).toBe(0);
    expect(lead.last<LobbySnapshot>(S2C.LOBBY)?.hostSocketId).toBe('s-lead');
  });

  it('seats only the first two members of a longer list, the leader first', async () => {
    const roomId = await room([{ userId: 'a' }, { userId: 'b' }, { userId: 'lead', isLeader: true }]);
    const lead = connect('s-lead', 'lead');
    const a = connect('s-a', 'a');
    const b = connect('s-b', 'b');
    present(lead, ticket('lead', roomId));
    present(a, ticket('a', roomId));
    present(b, ticket('b', roomId));
    expect(a.last(S2C.JOINED)).toBeDefined();
    expect(b.last(S2C.JOINED)).toBeUndefined();
    expect(b.errors()).toEqual(['Lobby not found.']);
  });

  it('seats through the contract too (seatWithTicket), using the socket server it is on', async () => {
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    const token = ticket('lead', roomId);
    const decoded = (await import('../../../../server/socket-server/party-contract')).verifyPartyTicket(token)!;
    await party().seatWithTicket!(lead as never, decoded);
    expect(lead.last<JoinedPayload>(S2C.JOINED)?.code).toBe(roomId);
  });
});

describe('a ticket seats its own member once', () => {
  it('refuses a ticket for another member, another game, a forged one and one for no room', async () => {
    const roomId = await room();
    const mem = connect('s-mem', 'mem');
    present(mem, ticket('lead', roomId));
    present(mem, ticket('mem', roomId, 'laundry-sort'));
    present(mem, `${ticket('mem', roomId).split('.')[0]}.forged`);
    present(mem, ticket('mem', 'NOROOM'));
    mem.fire(C2S.TICKET, { token: 42 });
    mem.fire(C2S.TICKET, undefined);
    expect(mem.errors()).toHaveLength(6);
    expect(mem.last(S2C.JOINED)).toBeUndefined();
  });

  it('refuses a stranger with no seat, even holding a real ticket for themselves', async () => {
    const roomId = await room();
    const stranger = connect('s-x', 'stranger');
    present(stranger, ticket('stranger', roomId));
    expect(stranger.errors()).toEqual(['Lobby not found.']);
  });

  it('refuses a replayed ticket after the member has left', async () => {
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    const mem = connect('s-mem', 'mem');
    present(lead, ticket('lead', roomId));
    const token = ticket('mem', roomId);
    present(mem, token);
    expect(mem.last(S2C.JOINED)).toBeDefined();

    mem.fire(C2S.LEAVE);
    const again = connect('s-mem-2', 'mem');
    present(again, token);
    expect(again.last(S2C.JOINED)).toBeUndefined();
    expect(again.errors()).toEqual(['That party invite is no longer valid.']);
  });

  it('treats the same socket presenting twice as a reload, not a second seat', async () => {
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    const token = ticket('lead', roomId);
    present(lead, token);
    present(lead, token);
    expect(lead.emitted.filter((e) => e.ev === S2C.JOINED)).toHaveLength(2);
    expect(lead.last<LobbySnapshot>(S2C.LOBBY)?.players).toHaveLength(1);
  });

  it('refuses a second socket for a member who already has a seat', async () => {
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    present(lead, ticket('lead', roomId));
    const other = connect('s-lead-2', 'lead');
    present(other, ticket('lead', roomId));
    expect(other.errors()).toEqual(['You already have a seat in this lobby.']);
  });

  it('refuses a guest with no account', async () => {
    const roomId = await room();
    const guest = new FakeSocket('s-guest', {}, io);
    sockets.set('s-guest', guest);
    registerDreamRiftHandlers(io as never, guest as never);
    present(guest, ticket('lead', roomId));
    expect(guest.last(S2C.JOINED)).toBeUndefined();
  });
});

describe('reclaiming a room the party never used', () => {
  it('removes an empty room, and is idempotent', async () => {
    const roomId = await room();
    party().reapIfEmpty!(roomId);
    party().reapIfEmpty!(roomId);
    const lead = connect('s-lead', 'lead');
    present(lead, ticket('lead', roomId));
    expect(lead.errors()).toEqual(['Lobby not found.']);
  });

  it('never removes a room with a player in it, and gives the host chair to who is there', async () => {
    const roomId = await room();
    const mem = connect('s-mem', 'mem');
    present(mem, ticket('mem', roomId));
    mem.emitted = [];
    party().reapIfEmpty!(roomId);
    party().reapIfEmpty!(roomId);

    // The member is told at once that the host chair is theirs, not at the next unrelated change.
    expect(mem.last<LobbySnapshot>(S2C.LOBBY)?.players.find((p) => p.userId === 'mem')?.isHost).toBe(true);
    expect(mem.last<LobbySnapshot>(S2C.LOBBY)?.hostSocketId).toBe('s-mem');

    // The room is still there, and the leader never came: the member is promoted so the room can start.
    mem.fire(C2S.READY, { ready: true });
    mem.fire(C2S.SET_SETTINGS, { difficulty: 'hard' });
    expect(mem.last<LobbySnapshot>(S2C.LOBBY)?.difficulty).toBe('hard');
    expect(mem.last<LobbySnapshot>(S2C.LOBBY)?.players.find((p) => p.userId === 'mem')?.isHost).toBe(true);
  });

  it('keeps the room for the second member when the first leaves before they arrive', async () => {
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    present(lead, ticket('lead', roomId));
    lead.fire(C2S.LEAVE);
    const mem = connect('s-mem', 'mem');
    present(mem, ticket('mem', roomId));
    expect(mem.last<JoinedPayload>(S2C.JOINED)?.code).toBe(roomId);
  });

  it('does not keep an emptied room past the window', async () => {
    vi.useFakeTimers();
    const roomId = await room();
    const lead = connect('s-lead', 'lead');
    present(lead, ticket('lead', roomId));
    vi.setSystemTime(Date.now() + 6 * 60_000);
    lead.fire(C2S.LEAVE);
    const mem = connect('s-mem', 'mem');
    present(mem, ticket('mem', roomId));
    expect(mem.errors()).toEqual(['Lobby not found.']);
  });
});
