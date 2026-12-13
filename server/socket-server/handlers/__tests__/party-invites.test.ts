/**
 * A party is joined by invitation only. The partyId is not a capability: every invitee and every kicked member
 * has seen it (and it sits on the invite Notification row), so `party:accept` needs a live, single-use invite,
 * and a member the leader kicked cannot accept their way back into the party, its voice room or its game
 * tickets.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Server, Socket } from 'socket.io';
import { PARTY_C2S, PARTY_S2C } from '../../../../lib/party/events';

const mocks = vi.hoisted(() => ({
  prisma: {
    follow: { findFirst: vi.fn() },
    userBlock: { findFirst: vi.fn() },
    notification: { create: vi.fn() },
  },
}));

vi.mock('../../prisma-client', () => ({ getPrismaClient: () => mocks.prisma }));
vi.mock('../../logger', () => ({ logger: { info: vi.fn(), warn: vi.fn(), error: vi.fn() } }));
vi.mock('../../rate-limit', () => ({ checkRateLimit: () => true }));
vi.mock('../matchmaking', () => ({ setPartyLookup: vi.fn() }));

import {
  PARTY_INVITE_LIFETIME_MS,
  PARTY_INVITES_PER_HOUR,
  handlePartyDisconnect,
  isPartyMember,
  registerPartyHandlers,
  resetPartyInviteThrottles,
} from '../party';

type Handler = (payload?: unknown) => unknown;
interface FakeSocket {
  id: string;
  data: Record<string, unknown>;
  handlers: Map<string, Handler>;
  emitted: { event: string; payload: unknown }[];
  on: (event: string, h: Handler) => void;
  emit: (event: string, payload?: unknown) => void;
  join: () => void;
  leave: () => void;
}

const sockets = new Map<string, FakeSocket>();
const roomEmits: { event: string; payload: unknown }[] = [];
const io = {
  sockets: { sockets },
  to: () => ({ emit: (event: string, payload: unknown) => void roomEmits.push({ event, payload }) }),
} as unknown as Server;

let seq = 0;
function connect(userId: string): FakeSocket {
  const s: FakeSocket = {
    id: `sock-${++seq}`,
    data: { userId, userName: userId },
    handlers: new Map(),
    emitted: [],
    on: (event, h) => void s.handlers.set(event, h),
    emit: (event, payload) => void s.emitted.push({ event, payload }),
    join: () => undefined,
    leave: () => undefined,
  };
  sockets.set(s.id, s);
  registerPartyHandlers(io, s as unknown as Socket);
  return s;
}

const call = async (s: FakeSocket, event: string, payload?: unknown) => {
  await s.handlers.get(event)?.(payload);
};
const errors = (s: FakeSocket) =>
  s.emitted.filter((e) => e.event === PARTY_S2C.ERROR).map((e) => (e.payload as { message: string }).message);

async function partyOf(leader: FakeSocket): Promise<string> {
  await call(leader, PARTY_C2S.CREATE);
  const state = [...roomEmits].reverse().find((e) => e.event === PARTY_S2C.STATE)?.payload as { id: string };
  return state.id;
}

beforeEach(() => {
  sockets.clear();
  roomEmits.length = 0;
  mocks.prisma.follow.findFirst.mockReset().mockResolvedValue({ id: 'follow' });
  mocks.prisma.userBlock.findFirst.mockReset().mockResolvedValue(null);
  resetPartyInviteThrottles();
  mocks.prisma.notification.create.mockReset().mockResolvedValue({});
});
afterEach(() => vi.useRealTimers());

describe('party:accept', () => {
  it('refuses anyone without an invite, even holding the partyId', async () => {
    const leader = connect('leader-1');
    const partyId = await partyOf(leader);
    const stranger = connect('stranger-1');
    await call(stranger, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'stranger-1')).toBe(false);
    expect(errors(stranger)).toContain('That invite has expired');
  });

  it('admits an invitee once: the invite is single use', async () => {
    const leader = connect('leader-2');
    const partyId = await partyOf(leader);
    const guest = connect('guest-2');
    await call(leader, PARTY_C2S.INVITE, { userId: 'guest-2' });
    await call(guest, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'guest-2')).toBe(true);

    await call(guest, PARTY_C2S.LEAVE);
    expect(isPartyMember(partyId, 'guest-2')).toBe(false);
    await call(guest, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'guest-2')).toBe(false);
  });

  it('an invite lapses after its lifetime', async () => {
    vi.useFakeTimers();
    const leader = connect('leader-3');
    const partyId = await partyOf(leader);
    const guest = connect('guest-3');
    await call(leader, PARTY_C2S.INVITE, { userId: 'guest-3' });
    vi.advanceTimersByTime(PARTY_INVITE_LIFETIME_MS + 1);
    await call(guest, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'guest-3')).toBe(false);
  });

  it('a kicked member cannot accept back in, nor be re-invited by another member; the leader can ask them back', async () => {
    const leader = connect('leader-4');
    const partyId = await partyOf(leader);
    const friend = connect('friend-4');
    const kicked = connect('kicked-4');
    for (const id of ['friend-4', 'kicked-4']) await call(leader, PARTY_C2S.INVITE, { userId: id });
    await call(friend, PARTY_C2S.ACCEPT, { partyId });
    await call(kicked, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'kicked-4')).toBe(true);

    await call(leader, PARTY_C2S.KICK, { userId: 'kicked-4' });
    expect(isPartyMember(partyId, 'kicked-4')).toBe(false);
    await call(kicked, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'kicked-4')).toBe(false);

    await call(friend, PARTY_C2S.INVITE, { userId: 'kicked-4' });
    expect(errors(friend)).toContain('Only the party leader can invite them back');
    await call(kicked, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'kicked-4')).toBe(false);

    await call(leader, PARTY_C2S.INVITE, { userId: 'kicked-4' });
    await call(kicked, PARTY_C2S.ACCEPT, { partyId });
    expect(isPartyMember(partyId, 'kicked-4')).toBe(true);
  });

  it('a member re-accepting from a new tab rebinds their seat to it', async () => {
    const leader = connect('leader-5');
    const partyId = await partyOf(leader);
    const tabA = connect('member-5');
    await call(leader, PARTY_C2S.INVITE, { userId: 'member-5' });
    await call(tabA, PARTY_C2S.ACCEPT, { partyId });

    const tabB = connect('member-5');
    await call(tabB, PARTY_C2S.ACCEPT, { partyId });
    expect(errors(tabB)).toEqual([]);
    // The old tab closing no longer drops the member: the seat follows tab B.
    handlePartyDisconnect(io, tabA as unknown as Socket);
    expect(isPartyMember(partyId, 'member-5')).toBe(true);
  });
});

describe('party:invite', () => {
  const invited = (s: FakeSocket) => s.emitted.filter((e) => e.event === PARTY_S2C.INVITED).length;

  it('needs the target to follow the inviter', async () => {
    const leader = connect('leader-6');
    await partyOf(leader);
    const target = connect('target-6');
    mocks.prisma.follow.findFirst.mockResolvedValue(null);
    await call(leader, PARTY_C2S.INVITE, { userId: 'target-6' });
    expect(invited(target)).toBe(0);
    expect(mocks.prisma.notification.create).not.toHaveBeenCalled();
    expect(mocks.prisma.follow.findFirst).toHaveBeenCalledWith(
      expect.objectContaining({ where: { followerId: 'target-6', followingId: 'leader-6' } }),
    );
  });

  it('refuses when either member has blocked the other, even with a follow edge', async () => {
    const leader = connect('leader-7');
    await partyOf(leader);
    const target = connect('target-7');
    mocks.prisma.userBlock.findFirst.mockResolvedValue({ blockerId: 'target-7' });
    await call(leader, PARTY_C2S.INVITE, { userId: 'target-7' });
    expect(invited(target)).toBe(0);
    expect(mocks.prisma.notification.create).not.toHaveBeenCalled();
    expect(errors(leader)).toContain('You can only invite people who follow you');
  });

  it('a repeated invite to a target holding a live one sends no second toast or row', async () => {
    const leader = connect('leader-8');
    await partyOf(leader);
    const target = connect('target-8');
    for (let i = 0; i < 5; i++) await call(leader, PARTY_C2S.INVITE, { userId: 'target-8' });
    expect(invited(target)).toBe(1);
    expect(mocks.prisma.notification.create).toHaveBeenCalledTimes(1);
  });

  it('new parties do not re-notify the same target inside the cooldown, from any socket', async () => {
    const target = connect('target-9');
    for (let i = 0; i < 4; i++) {
      const tab = connect('leader-9');
      await partyOf(tab);
      await call(tab, PARTY_C2S.INVITE, { userId: 'target-9' });
      await call(tab, PARTY_C2S.LEAVE);
    }
    expect(invited(target)).toBe(1);
    expect(mocks.prisma.notification.create).toHaveBeenCalledTimes(1);
  });

  it('caps invites per account per hour', async () => {
    const leader = connect('leader-10');
    await partyOf(leader);
    for (let i = 0; i < PARTY_INVITES_PER_HOUR + 3; i++) {
      // A fresh target each time, so neither the live-invite nor the notice rule applies.
      await call(leader, PARTY_C2S.INVITE, { userId: `t10-${i}` });
    }
    expect(mocks.prisma.notification.create).toHaveBeenCalledTimes(PARTY_INVITES_PER_HOUR);
    expect(errors(leader)).toContain('You have sent a lot of invites. Try again later');
  });
});
