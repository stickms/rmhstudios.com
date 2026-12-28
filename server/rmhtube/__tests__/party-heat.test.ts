/**
 * The "most replayed" heat curve counts viewers, not packets. A reaction is tapped only once MediaQueue's
 * validated() listener has accepted it (so the 30/min rule applies), and a member adds at most one to a
 * bucket of the playing item however many reactions or rewinds they send there.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const reactionUsed = vi.hoisted(() => vi.fn());
vi.mock('../stats-recorder', () => ({ statsRecorder: { reactionUsed } }));
vi.mock('../db-client', () => ({
  getDb: () => ({ $executeRaw: vi.fn(async () => 0) }),
  disconnectDb: () => Promise.resolve(),
}));
vi.mock('../logger', () => ({ logger: { error: vi.fn(), info: vi.fn(), warn: vi.fn() } }));

import { PartyHandler } from '../party-handler';
import { MediaQueue } from '../media-queue';
import { config } from '../config';
import { C2S, S2C } from '../../../lib/rmhtube/events';

let nextId = 0;

function setup() {
  const room = {
    id: 'room1',
    hostUserId: 'host',
    leaderUserId: 'host',
    members: new Map(),
    currentItem: { id: 'item1', url: 'https://www.youtube.com/watch?v=abcdefghijk', live: false },
    videoState: {
      playing: false,
      stalled: false,
      mode: 'vod',
      currentTime: 125,
      updatedAt: Date.now(),
      playbackRate: 1,
    },
  };
  const roomManager = { getRoomForUser: () => room };
  const io = { to: () => ({ emit: vi.fn() }) };
  const party = new PartyHandler(io as never, roomManager as never);
  const queue = new MediaQueue(io as never, roomManager as never, {} as never);
  queue.setReactionTap((r, userId) => party.noteReaction(r as never, userId));

  const connect = (userId: string) => {
    nextId += 1;
    const handlers = new Map<string, Array<(p: unknown) => void>>();
    const emitted: Array<[string, unknown]> = [];
    const socket = {
      id: `heat-sock-${nextId}`,
      data: { userId, userName: `Name ${userId}` },
      emit: (e: string, p: unknown) => emitted.push([e, p]),
      to: () => ({ emit: vi.fn() }),
      on: (e: string, fn: (p: unknown) => void) => handlers.set(e, [...(handlers.get(e) ?? []), fn]),
    };
    party.handleConnection(socket as never);
    queue.handleConnection(socket as never);
    const send = (e: string, p: unknown) => {
      for (const fn of handlers.get(e) ?? []) fn(p);
    };
    return { socket, handlers, emitted, send };
  };
  const heat = () => (party as unknown as { heat: Map<string, number> }).heat;
  return { room, party, connect, heat };
}

beforeEach(() => {
  reactionUsed.mockReset();
});

describe('rmhtube heat taps', () => {
  it('has one reaction listener, the rate-limited one', () => {
    const { connect } = setup();
    const a = connect('alice');
    expect(a.handlers.get(C2S.REACTION_SEND)).toHaveLength(1);
  });

  it('counts a member once per bucket, and stats only what the rate limit accepted', () => {
    const { connect, heat } = setup();
    const a = connect('alice');
    for (let i = 0; i < 100; i += 1) a.send(C2S.REACTION_SEND, { emoji: '🔥' });
    expect([...heat().values()]).toEqual([1]);
    const max = config.SOCKET_RATE_LIMITS['rmhtube:reaction:send']!.max;
    expect(reactionUsed).toHaveBeenCalledTimes(max);
    expect(a.emitted.filter(([e]) => e === S2C.ERROR)).toHaveLength(100 - max);
    // A second viewer is a second count.
    const b = connect('bob');
    b.send(C2S.REACTION_SEND, { emoji: '😂' });
    expect([...heat().values()]).toEqual([2]);
  });

  it('does not tap a reaction that fails validation', () => {
    const { connect, heat } = setup();
    const a = connect('alice');
    a.send(C2S.REACTION_SEND, { emoji: '' });
    a.send(C2S.REACTION_SEND, 'nope');
    expect(heat().size).toBe(0);
    expect(reactionUsed).not.toHaveBeenCalled();
  });

  it('counts the leader’s repeated rewinds to one moment once', () => {
    const { connect, heat, room } = setup();
    const leader = connect('host');
    for (let i = 0; i < 200; i += 1) leader.send(C2S.SYNC_SEEK, { time: 30 });
    expect([...heat().values()]).toEqual([1]);
    // A new item starts a fresh count.
    room.currentItem = { ...room.currentItem, id: 'item2' };
    leader.send(C2S.SYNC_SEEK, { time: 30 });
    expect([...heat().values()]).toEqual([2]);
  });
});
