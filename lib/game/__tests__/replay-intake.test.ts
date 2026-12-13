/**
 * `POST /api/replays` is not a second way in for a game with its own replay intake.
 *
 * A race ghost (`/api/replays/ghost`: unlisted, score bounded) and a Slice It replay (`/api/slice-it/replay`: only for
 * a board where the caller holds a stored best) are refused here before anything is saved; Lights Out, which the
 * generic route exists for, still saves.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({ saveReplay: vi.fn(async () => ({ id: 'r1', score: 7, sizeBytes: 10 })) }));

vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'member' }, session: {} }) } },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/replays.server', () => ({
  saveReplay: h.saveReplay,
  ReplayError: class ReplayError extends Error {},
}));

import { route } from '@/lib/game/api/replays.server';

const post = (body: Record<string, unknown>) =>
  handlersOf(route).POST!({
    params: {},
    request: new Request('https://rmhstudios.com/api/replays', {
      method: 'POST',
      headers: {
        cookie: 'better-auth.session_token=abc',
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
      },
      body: JSON.stringify(body),
    }),
  });

beforeEach(() => h.saveReplay.mockClear());

describe('POST /api/replays', () => {
  it('refuses a race ghost and a Slice It replay, saving nothing', async () => {
    for (const game of ['neon-driftway', 'slice-it']) {
      const res = await post({ game, data: {}, score: 2_147_483_647, durationMs: 1 });
      expect(res.status).toBe(400);
    }
    expect(h.saveReplay).not.toHaveBeenCalled();
  });

  it('still saves a Lights Out replay', async () => {
    const res = await post({ game: 'lights-out', data: { seed: 1, inputs: [[0, 0]] }, durationMs: 1000 });
    expect(res.status).toBe(201);
    expect(h.saveReplay).toHaveBeenCalledTimes(1);
  });
});
