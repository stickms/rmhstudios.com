import type { Socket } from 'socket.io';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { asyncMiddleware } from '../middleware';
import { joinRoom, leaveRoom } from '../rooms';

const fakeSocket = (over: Partial<Record<'join' | 'leave', () => unknown>>) =>
  ({ id: 's1', data: { userId: 'u1' }, ...over }) as unknown as Socket;
const tick = () => new Promise((resolve) => setImmediate(resolve));

describe('joinRoom and leaveRoom', () => {
  let logged: string[];
  beforeEach(() => {
    vi.stubEnv('LOG_LEVEL', 'error');
    logged = [];
    vi.spyOn(console, 'error').mockImplementation((line: string) => void logged.push(line));
  });
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.restoreAllMocks();
  });

  it('logs a join or leave the adapter refuses, with the room and the member', async () => {
    const refuse = () => Promise.reject(new Error('redis down'));
    const socket = fakeSocket({ join: refuse, leave: refuse });
    joinRoom(socket, 'lobby:1');
    leaveRoom(socket, 'lobby:2');
    await tick();
    expect(logged.map((line) => JSON.parse(line))).toMatchObject([
      { event: 'room_join_failed', room: 'lobby:1', socketId: 's1', userId: 'u1', error: 'Error: redis down' },
      { event: 'room_leave_failed', room: 'lobby:2' },
    ]);
  });

  it('takes the in-memory adapter, which returns nothing, and a socket that has gone', () => {
    joinRoom(fakeSocket({ join: () => undefined }), 'lobby:1');
    leaveRoom(undefined, 'lobby:1');
    expect(logged).toEqual([]);
  });
});

describe('asyncMiddleware', () => {
  const logger = { info: vi.fn(), warn: vi.fn(), error: vi.fn(), debug: vi.fn() };

  it('refuses the connection when the middleware rejects, instead of leaving it waiting', async () => {
    const next = vi.fn();
    asyncMiddleware(() => Promise.reject(new Error('boom')), logger)(fakeSocket({}), next);
    await tick();
    expect(next.mock.calls).toEqual([[new Error('SERVICE_UNAVAILABLE')]]);
    expect(logger.error).toHaveBeenCalledWith({ event: 'middleware_error', socketId: 's1', error: 'Error: boom' });
  });

  it('leaves a middleware that answers alone', async () => {
    const next = vi.fn();
    asyncMiddleware(async (_socket, done) => done(), logger)(fakeSocket({}), next);
    await tick();
    expect(next.mock.calls).toEqual([[]]);
  });
});
