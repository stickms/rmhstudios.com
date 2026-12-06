/**
 * The real numbers on Explore's stat cards: people on the site and posts written this week. Two cheap counts, cached
 * for ten minutes so the page never waits on them, each `null` when its query fails (the card is then left out rather
 * than showing a made-up figure). A result with a failed count is kept for only thirty seconds, so the card comes back
 * soon after the database does, while a failing database is not asked on every request.
 */
import { prisma } from '@/lib/prisma.server';
import { cached } from '@/lib/cached.server';
import { orFallback } from '@/lib/errors/settle';

const WEEK = 7 * 24 * 60 * 60 * 1000;
const TTL_MS = 10 * 60_000;
const INCOMPLETE_TTL_MS = 30_000;

export interface ExploreStats {
  people: number | null;
  posts: number | null;
}

export function getExploreStats(): Promise<ExploreStats> {
  return cached('explore:stats', TTL_MS, countStats, {
    ttlFor: (value) => (complete(value as ExploreStats) ? TTL_MS : INCOMPLETE_TTL_MS),
  });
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

/** Every count answered: only such a result is kept the full ten minutes. */
function complete(stats: ExploreStats): boolean {
  return stats.people !== null && stats.posts !== null;
}
