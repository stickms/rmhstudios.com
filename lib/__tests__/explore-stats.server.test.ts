import { beforeEach, describe, expect, it, vi } from 'vitest';

const prismaMock = vi.hoisted(() => ({
  user: { count: vi.fn() },
  rMHark: { count: vi.fn() },
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: prismaMock }));
// A failed count is reported through orFallback; keep that quiet and node-safe.
vi.spyOn(console, 'warn').mockImplementation(() => undefined);

import { invalidateCached } from '@/lib/cached.server';
import { getExploreStats } from '@/lib/explore-stats.server';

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

  it('a failed count is null and is not cached: the next request counts again', async () => {
    prismaMock.rMHark.count.mockRejectedValueOnce(new Error('connection lost'));
    expect(await getExploreStats()).toEqual({ people: 1200, posts: null });
    expect(await getExploreStats()).toEqual({ people: 1200, posts: 340 });
    expect(prismaMock.user.count).toHaveBeenCalledTimes(2);
    expect(prismaMock.rMHark.count).toHaveBeenCalledTimes(2);
    // Once both answered, the result is cached.
    await getExploreStats();
    expect(prismaMock.rMHark.count).toHaveBeenCalledTimes(2);
  });

  it('both counts failing gives two nulls, also not cached', async () => {
    prismaMock.user.count.mockRejectedValueOnce(new Error('down'));
    prismaMock.rMHark.count.mockRejectedValueOnce(new Error('down'));
    expect(await getExploreStats()).toEqual({ people: null, posts: null });
    expect(await getExploreStats()).toEqual({ people: 1200, posts: 340 });
  });
});
