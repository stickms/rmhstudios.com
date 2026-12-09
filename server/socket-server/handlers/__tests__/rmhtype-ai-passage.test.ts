/**
 * A solo run with a topic costs a paid DeepSeek call. The games hub lets anonymous sockets in and a per-socket
 * bucket resets on every reconnect, so a topic passage needs a signed-in account, and the AI bucket belongs to the
 * account (a second socket shares it), not to the socket.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const state = vi.hoisted(() => ({ generate: vi.fn(async () => 'a generated passage about the topic') }));

vi.mock('../../prisma-client', () => ({
  getPrismaClient: () =>
    new Proxy(
      {},
      {
        get: () =>
          new Proxy(
            {},
            {
              get: () => async () => null,
            },
          ),
      },
    ),
}));
vi.mock('../../economy', () => ({ awardAppProgress: vi.fn() }));
vi.mock('../../logger', () => ({
  logger: { info: vi.fn(), warn: vi.fn(), error: vi.fn(), debug: vi.fn() },
}));
vi.mock('../../../../lib/ai/text.server', () => ({ generateTypingPassage: state.generate }));

import { registerRmhTypeHandlers } from '../rmhtype';

type Handler = (payload?: unknown) => unknown;
interface FakeSocket {
  id: string;
  connected: boolean;
  data: Record<string, unknown>;
  handlers: Map<string, Handler>;
  emitted: { event: string; payload: unknown }[];
  on: (event: string, h: Handler) => void;
  emit: (event: string, payload?: unknown) => void;
  join: () => void;
  leave: () => void;
}

const io = {
  sockets: { sockets: new Map() },
  to: () => ({ emit: () => undefined, volatile: { emit: () => undefined } }),
} as never;

let seq = 0;
function connect(userId?: string): FakeSocket {
  const s: FakeSocket = {
    id: `ai-sock${++seq}`,
    connected: true,
    data: userId ? { userId, userName: userId } : {},
    handlers: new Map(),
    emitted: [],
    on: (event, h) => void s.handlers.set(event, h),
    emit: (event, payload) => void s.emitted.push({ event, payload }),
    join: () => undefined,
    leave: () => undefined,
  };
  registerRmhTypeHandlers(io, s as never);
  return s;
}

const start = async (s: FakeSocket) => {
  void s.handlers.get('rmhtype:solo:start')?.({ difficulty: 'easy', topic: 'volcanoes' });
  await vi.advanceTimersByTimeAsync(0);
  await vi.advanceTimersByTimeAsync(0);
};
const saw = (s: FakeSocket, event: string) => s.emitted.some((e) => e.event === event);

beforeEach(() => {
  vi.useFakeTimers();
  state.generate.mockClear();
});
afterEach(() => vi.useRealTimers());

describe('rmhtype topic passages', () => {
  it('an anonymous socket never reaches DeepSeek, and still gets a run', async () => {
    const anon = connect();
    await start(anon);
    expect(state.generate).not.toHaveBeenCalled();
    expect(saw(anon, 'rmhtype:solo:aiUnavailable')).toBe(true);
    expect(saw(anon, 'rmhtype:error')).toBe(false);
  });

  it('a signed-in player gets a generated passage', async () => {
    const player = connect('ai-player-1');
    await start(player);
    expect(state.generate).toHaveBeenCalledTimes(1);
  });

  it('a second socket for the same account shares the AI bucket', async () => {
    const first = connect('ai-player-2');
    for (let i = 0; i < 4; i++) await start(first);
    expect(state.generate).toHaveBeenCalledTimes(4);

    const second = connect('ai-player-2');
    await start(second);
    expect(state.generate).toHaveBeenCalledTimes(4);
    expect(saw(second, 'rmhtype:error')).toBe(true);
  });
});
