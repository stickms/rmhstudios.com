/**
 * Neon Driftway's ability in a race: the hub counts the pickups a client reports and spends from that count, so the
 * slowdown works online. A client can claim no more than a car holds, no faster than the road hands them out, and only
 * while it races.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../rate-limit', () => ({ checkRateLimit: () => true }));

import { handleNeonDriftwayDisconnect, registerNeonDriftwayHandlers } from '../neon-driftway';

type Handler = (payload?: unknown) => void;

let sent: { event: string; payload: unknown }[];
const io = {
  to: () => ({ emit: (event: string, payload: unknown) => void sent.push({ event, payload }) }),
} as never;
let seq = 0;

function connect() {
  const handlers = new Map<string, Handler>();
  const socket = {
    id: `ndw-sock-${++seq}`,
    on: (event: string, handler: Handler) => void handlers.set(event, handler),
    to: () => ({ emit: () => undefined }),
    join: () => undefined,
    leave: () => undefined,
  };
  registerNeonDriftwayHandlers(io, socket as never);
  return { socket, call: (event: string, payload: object) => handlers.get(event)?.(payload) };
}

const roomId = 'ndw-ability';
const slowdowns = () => sent.filter((e) => e.event === 'ndw:slowdownApplied').length;

describe('the ability in a race', () => {
  let one: ReturnType<typeof connect>;
  let two: ReturnType<typeof connect>;

  beforeEach(() => {
    vi.useFakeTimers();
    sent = [];
    one = connect();
    two = connect();
    one.call('ndw:joinLobby', { roomId, playerName: 'One' });
    two.call('ndw:joinLobby', { roomId, playerName: 'Two' });
  });

  afterEach(() => {
    handleNeonDriftwayDisconnect(io, one.socket as never);
    handleNeonDriftwayDisconnect(io, two.socket as never);
    vi.useRealTimers();
  });

  const race = () => {
    one.call('ndw:startGame', { roomId, levelId: 1 });
    vi.advanceTimersByTime(3000);
  };
  const pickup = () => one.call('ndw:abilityPickup', { roomId });
  const fire = () => one.call('ndw:abilityUsed', { roomId });
  /** Uses until the hub has nothing left to spend, past the cooldown each time. */
  const spendAll = () => {
    const before = slowdowns();
    for (let i = 0; i < 10; i++) {
      vi.advanceTimersByTime(5000);
      fire();
    }
    return slowdowns() - before;
  };

  it('spends what was picked up, on another racer, once', () => {
    race();
    fire();
    expect(slowdowns()).toBe(0);
    pickup();
    fire();
    expect(sent.find((e) => e.event === 'ndw:slowdownApplied')?.payload).toMatchObject({
      senderId: one.socket.id,
      targetId: two.socket.id,
    });
    expect(spendAll()).toBe(0);
  });

  it('holds three at most', () => {
    race();
    for (let i = 0; i < 8; i++) {
      vi.advanceTimersByTime(500);
      pickup();
    }
    expect(spendAll()).toBe(3);
  });

  it('counts pickups no faster than the road hands them out', () => {
    race();
    pickup();
    pickup();
    vi.advanceTimersByTime(249);
    pickup();
    expect(spendAll()).toBe(1);
  });

  it('keeps the cooldown between uses', () => {
    race();
    pickup();
    vi.advanceTimersByTime(300);
    pickup();
    fire();
    vi.advanceTimersByTime(4999);
    fire();
    expect(slowdowns()).toBe(1);
    vi.advanceTimersByTime(1);
    fire();
    expect(slowdowns()).toBe(2);
  });

  it('counts nothing before the race or after finishing it', () => {
    pickup();
    one.call('ndw:startGame', { roomId, levelId: 1 });
    vi.advanceTimersByTime(1000);
    pickup();
    vi.advanceTimersByTime(2000);
    expect(spendAll()).toBe(0);
    one.call('ndw:playerFinished', { roomId, finalScore: 1 });
    pickup();
    expect(spendAll()).toBe(0);
  });
});
