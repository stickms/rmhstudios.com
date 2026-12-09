import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * RMHStudy chat reactions are kept for the room's life and re-sent to every member with each room state, so the hub
 * takes only the chat's own reaction set: an open string let one member grow the hub's memory, and every broadcast,
 * without bound. The status change that re-sends the room state is metered too.
 */

vi.mock('../../prisma-client', async () => {
  const { shapeChecked } = await import('../../../../lib/db/query-shape');
  return {
    getPrismaClient: () =>
      shapeChecked({
        featureRestriction: { findMany: async () => [] },
      }),
  };
});
vi.mock('../../economy', () => ({ awardAppProgress: vi.fn() }));

import { registerRmhStudyHandlers } from '../rmhstudy';
import { clearRestrictionCache } from '../../../../lib/moderation/restrictions-core';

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
  to: () => ({ emit: (event: string, payload?: unknown) => roomEmits.push({ event, payload }) }),
} as never;

function connect(id: string, userName: string, userId = id): FakeSocket {
  const s: FakeSocket = {
    id,
    data: { userId, userName },
    handlers: new Map(),
    emitted: [],
    on: (event, handler) => void s.handlers.set(event, handler),
    emit: (event, payload) => void s.emitted.push({ event, payload }),
    join: () => undefined,
    leave: () => undefined,
  };
  sockets.set(id, s);
  registerRmhStudyHandlers(io, s as never);
  return s;
}

const call = (s: FakeSocket, event: string, payload?: unknown) => s.handlers.get(event)?.(payload);
const reactionEmits = () => roomEmits.filter((e) => e.event === 'rmhstudy:chat:reaction');

type ChatLine = { id: string; reactions: Record<string, string[]> };
type RoomState = { roomCode: string; chat: ChatLine[] };
const lastState = (s: FakeSocket) =>
  [...s.emitted].reverse().find((e) => e.event === 'rmhstudy:room:state')?.payload as RoomState;

let seq = 0;
async function roomWithLine() {
  seq++;
  const host = connect(`react-host${seq}`, 'Host');
  const guest = connect(`react-guest${seq}`, 'Guest');
  call(host, 'rmhstudy:room:create', { settings: {} });
  const code = lastState(host).roomCode;
  call(guest, 'rmhstudy:room:join', { roomCode: code });
  await call(host, 'rmhstudy:room:chat', { roomCode: code, message: 'hello' });
  const line = roomEmits.filter((e) => e.event === 'rmhstudy:room:chat').at(-1)?.payload as ChatLine;
  return { host, guest, code, messageId: line.id };
}

beforeEach(() => {
  roomEmits.length = 0;
  clearRestrictionCache();
});

describe('RMHStudy chat reactions', () => {
  it('keeps and sends a reaction from the chat set', async () => {
    const { guest, messageId } = await roomWithLine();
    call(guest, 'rmhstudy:chat:react', { messageId, emoji: '👍' });
    expect(reactionEmits()).toEqual([
      { event: 'rmhstudy:chat:reaction', payload: { messageId, reactions: { '👍': [guest.id] } } },
    ]);
  });

  it('refuses a 10,000-character emoji and one outside the set, keeping nothing', async () => {
    const { host, guest, code, messageId } = await roomWithLine();
    call(guest, 'rmhstudy:chat:react', { messageId, emoji: 'x'.repeat(10_000) });
    call(guest, 'rmhstudy:chat:react', { messageId, emoji: '🍕' });
    call(guest, 'rmhstudy:chat:react', { messageId, emoji: { toString: () => '👍' } });
    expect(reactionEmits()).toEqual([]);

    // The next room state carries no reaction for the line.
    call(guest, 'rmhstudy:room:status', { roomCode: code, status: 'break' });
    const line = lastState(host).chat.find((m) => m.id === messageId);
    expect(line?.reactions).toEqual({});
  });

  it('refuses an oversized message id', async () => {
    const { guest } = await roomWithLine();
    call(guest, 'rmhstudy:chat:react', { messageId: 'st_'.padEnd(10_000, 'a'), emoji: '👍' });
    expect(reactionEmits()).toEqual([]);
  });

  it('meters status changes, which re-send the room state to every member', async () => {
    const { host, guest, code } = await roomWithLine();
    const statesBefore = host.emitted.filter((e) => e.event === 'rmhstudy:room:state').length;
    for (let i = 0; i < 100; i++) {
      call(guest, 'rmhstudy:room:status', { roomCode: code, status: i % 2 ? 'studying' : 'break' });
    }
    const broadcasts = host.emitted.filter((e) => e.event === 'rmhstudy:room:state').length - statesBefore;
    expect(broadcasts).toBe(30);
  });

  it('keeps the limit across a reconnect (a new socket for the same member)', async () => {
    const { host, guest, code } = await roomWithLine();
    for (let i = 0; i < 30; i++) call(guest, 'rmhstudy:room:status', { roomCode: code, status: 'break' });
    const statesBefore = host.emitted.filter((e) => e.event === 'rmhstudy:room:state').length;

    // The same account on a fresh socket id: rejoining is allowed, but the status allowance is already spent.
    const again = connect(`${guest.id}-reconnected`, 'Guest', guest.id);
    call(again, 'rmhstudy:room:join', { roomCode: code });
    const afterJoin = host.emitted.filter((e) => e.event === 'rmhstudy:room:state').length;
    call(again, 'rmhstudy:room:status', { roomCode: code, status: 'studying' });
    expect(host.emitted.filter((e) => e.event === 'rmhstudy:room:state').length).toBe(afterJoin);
    expect(afterJoin).toBeGreaterThanOrEqual(statesBefore);
  });
});
