import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const prismaMock = vi.hoisted(() => ({
  user: { count: vi.fn() },
  rMHark: { count: vi.fn() },
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: prismaMock }));
// A failed count is reported through orFallback; keep that quiet and node-safe.
vi.spyOn(console, 'warn').mockImplementation(() => undefined);

import { invalidateCached } from '@/lib/cached.server';
import { getExploreStats } from '@/lib/explore-stats.server';

afterEach(() => {
  vi.useRealTimers();
});
beforeEach(async () => {
  await invalidateCached('explore:stats');
  prismaMock.user.count.mockReset().mockResolvedValue(1200);
  prismaMock.rMHark.count.mockReset().mockResolvedValue(340);
});

describe('getExploreStats', () => {
  it('counts people and this week’s posts, and serves a repeat from the cache', async () => {
    expect(await getExploreStats()).toEqual({ people: 1200, posts: 340 });
    expect(await getExploreStats()).toEqual({ people: 1200, posts: 340 });
    expect(prismaMock.user.count).toHaveBeenCalledTimes(1);
    expect(prismaMock.rMHark.count).toHaveBeenCalledTimes(1);
  });

  it('a failed count is null and kept only 30 s: the card comes back soon after the database does', async () => {
    vi.useFakeTimers();
    prismaMock.rMHark.count.mockRejectedValueOnce(new Error('connection lost'));
    expect(await getExploreStats()).toEqual({ people: 1200, posts: null });
    // Within the short window the incomplete result is served, so a failing database is not asked on every request.
    await vi.advanceTimersByTimeAsync(29_000);
    expect(await getExploreStats()).toEqual({ people: 1200, posts: null });
    expect(prismaMock.rMHark.count).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(await getExploreStats()).toEqual({ people: 1200, posts: 340 });
    expect(prismaMock.rMHark.count).toHaveBeenCalledTimes(2);
    // Complete now: kept the full ten minutes.
    await vi.advanceTimersByTimeAsync(5 * 60_000);
    await getExploreStats();
    expect(prismaMock.rMHark.count).toHaveBeenCalledTimes(2);
  });

  it('both counts failing gives two nulls, also kept only 30 s', async () => {
    vi.useFakeTimers();
    prismaMock.user.count.mockRejectedValueOnce(new Error('down'));
    prismaMock.rMHark.count.mockRejectedValueOnce(new Error('down'));
    expect(await getExploreStats()).toEqual({ people: null, posts: null });
    await vi.advanceTimersByTimeAsync(31_000);
    expect(await getExploreStats()).toEqual({ people: 1200, posts: 340 });
  });
});
