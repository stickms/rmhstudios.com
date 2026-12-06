/**
 * The real numbers on Explore's stat cards: people on the site and posts written this week. Two cheap counts, cached
 * for ten minutes so the page never waits on them, each `null` when its query fails (the card is then left out rather
 * than showing a made-up figure). A result with a failed count is not cached, so the next request asks again rather
 * than leaving the card out for ten minutes.
 */
import { prisma } from '@/lib/prisma.server';
import { cached } from '@/lib/cached.server';
import { orFallback } from '@/lib/errors/settle';

const WEEK = 7 * 24 * 60 * 60 * 1000;

export interface ExploreStats {
  people: number | null;
  posts: number | null;
}

export function getExploreStats(): Promise<ExploreStats> {
  return cached('explore:stats', 10 * 60_000, countStats, { shouldCache: (value) => complete(value as ExploreStats) });
}

async function countStats(): Promise<ExploreStats> {
  const now = new Date();
  const [people, posts] = await Promise.all([
    // People, as the sitemap counts them: no bots, no one under a live ban.
    orFallback(
      prisma.user.count({
        where: { isBot: false, OR: [{ bannedUntil: null }, { bannedUntil: { lt: now } }] },
      }),
      null,
      { source: 'explore-stats:people' },
    ),
    orFallback(
      prisma.rMHark.count({ where: { deletedAt: null, createdAt: { gte: new Date(now.getTime() - WEEK) } } }),
      null,
      { source: 'explore-stats:posts' },
    ),
  ]);
  return { people, posts };
}

/** Every count answered: only such a result is cached. */
function complete(stats: ExploreStats): boolean {
  return stats.people !== null && stats.posts !== null;
}
