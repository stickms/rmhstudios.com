import type { Socket } from 'socket.io';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { z } from 'zod';
import { validated as rmhbox } from '../../rmhbox/schemas';
import { validated as rmhtube } from '../../rmhtube/schemas';

const limited = vi.hoisted(() => ({ checkRateLimit: () => true }));
vi.mock('../../rmhbox/rate-limit', () => limited);
vi.mock('../../rmhtube/rate-limit', () => limited);

describe.each([
  ['rmhbox', rmhbox],
  ['rmhtube', rmhtube],
])('%s validated()', (_hub, validated) => {
  const emit = vi.fn();
  const socket = { id: 's1', data: {}, emit } as unknown as Socket;
  beforeEach(() => emit.mockClear());

  it.each([
    [
      'throws',
      () => {
        throw new Error('boom');
      },
    ],
    ['rejects', () => Promise.reject(new Error('boom'))],
  ])('tells the client when a handler %s', async (_how, handler) => {
    validated(socket, 'x', z.object({}), handler)({});
    await new Promise((resolve) => setImmediate(resolve));
    expect(emit).toHaveBeenCalledTimes(1);
    expect(emit.mock.calls[0]![1]).toMatchObject({ code: 'INTERNAL_ERROR' });
  });
});
