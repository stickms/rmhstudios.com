/**
 * A ranked result still comes from one reporter, so one pair of accounts can only move each other's rating a bounded
 * number of times a day: past the pair's daily cap a report resolves the challenge with no Elo change.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  challenge: {
    id: 'ch-1',
    game: 'chess',
    challengerId: 'member',
    opponentId: 'alt',
    status: 'accepted',
    winnerId: null as string | null,
  },
  recent: 0,
  count: vi.fn(async (_args: unknown) => 0),
  updateMany: vi.fn(async (_args: unknown) => ({ count: 1 })),
  apply: vi.fn(async (_args: unknown) => ({ challengerRating: 1216, opponentRating: 1184 })),
}));

vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'member' }, session: {} }) } },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rankedChallenge: {
      findUnique: async () => ({ ...h.challenge }),
      updateMany: h.updateMany,
      count: h.count,
    },
  },
}));
vi.mock('@/lib/ranked/engine.server', () => ({ applyChallengeResult: h.apply }));

import { route } from '@/lib/ranked/api/ranked.challenge.$id.server';

const report = (result: 'win' | 'loss' | 'draw') =>
  handlersOf(route).POST!({
    params: { id: 'ch-1' },
    request: new Request('https://rmhstudios.com/api/ranked/challenge/ch-1', {
      method: 'POST',
      headers: {
        cookie: 'better-auth.session_token=abc',
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
      },
      body: JSON.stringify({ action: 'report', result }),
    }),
  });

beforeEach(() => {
  h.count.mockReset();
  h.count.mockImplementation(async () => h.recent);
  h.updateMany.mockClear();
  h.apply.mockClear();
});

describe('POST /api/ranked/challenge/$id report', () => {
  it('rates a pair’s first results of the day', async () => {
    h.recent = 1;
    const res = await report('win');
    expect(res.status).toBe(200);
    expect(await res.json()).toMatchObject({ success: true, rated: true });
    expect(h.apply).toHaveBeenCalledTimes(1);
  });

  it('resolves, unrated, once the pair has settled its daily cap', async () => {
    h.recent = 2;
    const res = await report('win');
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ success: true, rated: false });
    // The challenge is still closed, so it cannot be reported again.
    expect(h.updateMany).toHaveBeenCalledTimes(1);
    expect(h.apply).not.toHaveBeenCalled();
  });

  it('counts the pair either way round, in this game, in the last day, not this challenge', async () => {
    h.recent = 0;
    await report('draw');
    const where = (h.count.mock.calls[0]?.[0] as { where: Record<string, unknown> }).where;
    expect(where).toMatchObject({ id: { not: 'ch-1' }, game: 'chess', status: 'done' });
    expect(where.OR).toEqual([
      { challengerId: 'member', opponentId: 'alt' },
      { challengerId: 'alt', opponentId: 'member' },
    ]);
    const since = (where.resolvedAt as { gte: Date }).gte.getTime();
    expect(Date.now() - since).toBeGreaterThanOrEqual(24 * 60 * 60 * 1000 - 1_000);
    expect(Date.now() - since).toBeLessThanOrEqual(24 * 60 * 60 * 1000 + 1_000);
  });
});
