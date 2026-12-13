/**
 * Game hubs — server logic (§6). Ratings/reviews (with helpful votes) and
 * player guides (markdown + revisions). Aggregate ratings are cached.
 *
 * Play-gating (review only after a recorded play) is a follow-up: the ~20
 * games use heterogeneous player models, so a generic gate needs
 * reportGameResult adoption. v1 allows one review per signed-in user per game.
 */
import { prisma } from '@/lib/prisma.server';
import { enqueueGameUpdateFanout } from '@/lib/arcade/updates-jobs.server';
import { cached, invalidateCached } from '@/lib/cached.server';
import { games } from '@/lib/catalog';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';
import type { RatingAgg, ReviewView, GuideSummary } from '@/lib/games/reviews';
import { canViewPlaytime, isPlaytimePrivacy } from '@/lib/playtime/privacy';
import { GAME_CONTENT_REMOVED } from '@/lib/games/moderation';
import { redisRateLimit } from '@/lib/redis.server';
import { rateLimit } from '@/lib/rate-limit';

/**
 * Guide fan-outs one author may start in a rolling day. Any member can write a guide for any game and each guide
 * tells every follower of that game, so publishing is a broadcast; past this the guide still goes live but its
 * followers are not notified. Shared across processes through Redis, the in-process limiter as the fallback.
 */
export const GUIDE_FANOUTS_PER_DAY = 3;
const DAY_MS = 24 * 60 * 60 * 1000;

async function takeGuideFanout(authorId: string): Promise<boolean> {
  // `redisRateLimit` answers null on its own failure, which falls back to the in-process limiter.
  const shared = await redisRateLimit(`guide-fanout:${authorId}`, GUIDE_FANOUTS_PER_DAY, DAY_MS);
  return (
    shared ??
    rateLimit(authorId, { limit: GUIDE_FANOUTS_PER_DAY, windowMs: DAY_MS, prefix: 'guide-fanout', applyMultiplier: false })
  ).allowed;
}

export class GameMetaError extends Error {}

export function isValidGame(gameId: string): boolean {
  return games.some((g) => g.id === gameId);
}

const aggKey = (gameId: string) => `game-rating:${gameId}`;

/** Drop a game's cached rating (a takedown shows in the rating at once, not after the 60-second cache). */
export function invalidateRatingCache(gameId: string): void {
  void invalidateCached(aggKey(gameId));
}

export async function getRatingAgg(gameId: string): Promise<RatingAgg> {
  return cached(
    aggKey(gameId),
    60_000,
    async () => {
      const [res, byStars] = await Promise.all([
        // A review a moderator removed counts for nothing (s14-08).
        prisma.gameReview.aggregate({
          where: { gameId, moderatedAt: null },
          _avg: { stars: true },
          _count: { _all: true },
        }),
        prisma.gameReview.groupBy({
          by: ['stars'],
          where: { gameId, stars: { gte: 4 }, moderatedAt: null },
          _count: { _all: true },
        }),
      ]);
      const agg: RatingAgg = {
        average: res._avg.stars ? Math.round(res._avg.stars * 10) / 10 : 0,
        count: res._count._all,
        positive: byStars.reduce((n, r) => n + r._count._all, 0),
      };
      return agg;
    },
    { l2: false },
  );
}

/** Ratings for many games at once (games directory badges). */
export async function getRatingAggs(gameIds: string[]): Promise<Record<string, RatingAgg>> {
  const rows = await prisma.gameReview.groupBy({
    by: ['gameId'],
    where: { gameId: { in: gameIds }, moderatedAt: null },
    _avg: { stars: true },
    _count: { _all: true },
  });
  const out: Record<string, RatingAgg> = {};
  for (const r of rows) {
    out[r.gameId] = {
      average: r._avg.stars ? Math.round(r._avg.stars * 10) / 10 : 0,
      count: r._count._all,
    };
  }
  return out;
}

export async function listReviews(
  gameId: string,
  viewerId: string | null,
  sort: 'helpful' | 'recent' = 'helpful',
): Promise<ReviewView[]> {
  // Other members see only reviews no moderator removed; the author also sees their own, marked removed (s14-08).
  const reviews = await prisma.gameReview.findMany({
    where: { gameId, OR: [{ moderatedAt: null }, ...(viewerId ? [{ userId: viewerId }] : [])] },
    orderBy: { createdAt: 'desc' },
    take: 100,
    select: {
      id: true,
      userId: true,
      stars: true,
      body: true,
      createdAt: true,
      updatedAt: true,
      moderatedAt: true,
      user: { select: userDisplaySelect },
      votes: { select: { userId: true, helpful: true } },
    },
  });
  const ids = reviews.map((r) => r.id);
  const authorIds = [...new Set(reviews.map((r) => r.userId))];
  const [plays, followed, awardRows] = await Promise.all([
    viewerId && authorIds.length
      ? prisma.gamePlaytime.findMany({
          where: { gameId, userId: { in: authorIds } },
          select: { userId: true, totalSeconds: true, user: { select: { playtimePrivacy: true } } },
        })
      : Promise.resolve([]),
    viewerId && authorIds.length
      ? prisma.follow.findMany({
          where: { followerId: viewerId, followingId: { in: authorIds } },
          select: { followingId: true },
        })
      : Promise.resolve([]),
    ids.length
      ? prisma.contentAward.groupBy({
          by: ['entityId', 'awardId'],
          where: { entityType: 'review', entityId: { in: ids }, hidden: false },
          _count: { awardId: true },
        })
      : Promise.resolve([]),
  ]);
  const follows = new Set(followed.map((f) => f.followingId));
  // Time on record is shown only where the author's setting lets this viewer see it.
  const playtime = new Map<string, number>();
  for (const p of plays) {
    const setting = isPlaytimePrivacy(p.user.playtimePrivacy) ? p.user.playtimePrivacy : 'private';
    if (
      canViewPlaytime(setting, {
        viewerId,
        ownerId: p.userId,
        viewerFollowsOwner: follows.has(p.userId),
      })
    ) {
      playtime.set(p.userId, p.totalSeconds);
    }
  }
  const awardsByReview = new Map<string, { awardId: string; count: number }[]>();
  for (const a of awardRows) {
    const list = awardsByReview.get(a.entityId) ?? [];
    list.push({ awardId: a.awardId, count: a._count.awardId });
    awardsByReview.set(a.entityId, list);
  }

  const mapped = reviews.map((r): ReviewView => {
    const helpfulCount = r.votes.filter((v) => v.helpful).length;
    const author = resolveUser(r.user);
    return {
      id: r.id,
      userId: r.userId,
      stars: r.stars,
      body: r.body,
      createdAt: r.createdAt.toISOString(),
      updatedAt: r.updatedAt.toISOString(),
      helpfulCount,
      author: { name: author.name, handle: author.handle, image: author.image },
      myVote: viewerId ? (r.votes.find((v) => v.userId === viewerId)?.helpful ?? null) : null,
      isMine: viewerId === r.userId,
      removed: Boolean(r.moderatedAt),
      playtimeSeconds: playtime.get(r.userId) ?? null,
      awards: (awardsByReview.get(r.id) ?? []).sort((a, b) => b.count - a.count),
    };
  });
  if (sort === 'helpful') mapped.sort((a, b) => b.helpfulCount - a.helpfulCount);
  return mapped;
}

export async function upsertReview(
  userId: string,
  gameId: string,
  data: { stars: number; body?: string | null },
): Promise<void> {
  if (!isValidGame(gameId)) throw new GameMetaError('UNKNOWN_GAME');
  // A removed review cannot be edited; the stamp is never written here, so no write can lift it either.
  const existing = await prisma.gameReview.findUnique({
    where: { userId_gameId: { userId, gameId } },
    select: { moderatedAt: true },
  });
  if (existing?.moderatedAt) throw new GameMetaError(GAME_CONTENT_REMOVED);
  await prisma.gameReview.upsert({
    where: { userId_gameId: { userId, gameId } },
    create: { userId, gameId, stars: data.stars, body: data.body ?? null },
    update: { stars: data.stars, body: data.body ?? null },
  });
  void invalidateCached(aggKey(gameId));
}

export async function deleteReview(userId: string, gameId: string): Promise<void> {
  // A removed review stays: deleting it and writing again would bring it back (s14-08).
  const res = await prisma.gameReview.deleteMany({ where: { userId, gameId, moderatedAt: null } });
  if (res.count === 0) {
    const removed = await prisma.gameReview.findUnique({
      where: { userId_gameId: { userId, gameId } },
      select: { moderatedAt: true },
    });
    if (removed?.moderatedAt) throw new GameMetaError(GAME_CONTENT_REMOVED);
  }
  void invalidateCached(aggKey(gameId));
}

export async function voteReview(
  userId: string,
  reviewId: string,
  helpful: boolean,
): Promise<void> {
  const review = await prisma.gameReview.findUnique({
    where: { id: reviewId },
    select: { userId: true, moderatedAt: true },
  });
  // A removed review is gone to everyone else, so there is nothing to vote on.
  if (!review || review.moderatedAt) throw new GameMetaError('NOT_FOUND');
  if (review.userId === userId) throw new GameMetaError('OWN_REVIEW');
  await prisma.gameReviewVote.upsert({
    where: { reviewId_userId: { reviewId, userId } },
    create: { reviewId, userId, helpful },
    update: { helpful },
  });
}

export async function unvoteReview(userId: string, reviewId: string): Promise<void> {
  await prisma.gameReviewVote.deleteMany({ where: { reviewId, userId } });
}

// ── Guides ──────────────────────────────────────────────────────────────────

export async function listGuides(gameId: string, viewerId: string | null): Promise<GuideSummary[]> {
  const guides = await prisma.gameGuide.findMany({
    where: {
      gameId,
      // Published guides no moderator removed, and the viewer's own (a removed one marked as such), s14-08.
      OR: [{ published: true, moderatedAt: null }, ...(viewerId ? [{ authorId: viewerId }] : [])],
    },
    orderBy: { updatedAt: 'desc' },
    take: 100,
    select: {
      id: true,
      authorId: true,
      title: true,
      published: true,
      moderatedAt: true,
      updatedAt: true,
      author: { select: userDisplaySelect },
    },
  });
  return guides.map((g) => {
    const a = resolveUser(g.author);
    return {
      id: g.id,
      title: g.title,
      published: g.published,
      updatedAt: g.updatedAt.toISOString(),
      author: { name: a.name, handle: a.handle },
      isMine: viewerId !== null && g.authorId === viewerId,
      removed: Boolean(g.moderatedAt),
    };
  });
}

/**
 * How many published guides a game has. Split from `listGuides` because the OG
 * card wants the figure and nothing else — pulling a hundred rows with their
 * authors resolved, to call `.length` on them, is the expensive way to count.
 */
export async function countPublishedGuides(gameId: string): Promise<number> {
  return prisma.gameGuide.count({ where: { gameId, published: true, moderatedAt: null } });
}

export async function getGuide(id: string, viewerId: string | null) {
  const guide = await prisma.gameGuide.findUnique({
    where: { id },
    select: {
      id: true,
      gameId: true,
      authorId: true,
      title: true,
      body: true,
      published: true,
      moderatedAt: true,
      updatedAt: true,
      author: { select: userDisplaySelect },
    },
  });
  if (!guide) return null;
  if (!guide.published && guide.authorId !== viewerId) return null;
  // A guide a moderator removed is gone to everyone but its author (s14-08).
  if (guide.moderatedAt && guide.authorId !== viewerId) return null;
  const a = resolveUser(guide.author);
  return {
    id: guide.id,
    gameId: guide.gameId,
    authorId: guide.authorId,
    title: guide.title,
    body: guide.body,
    published: guide.published,
    removed: Boolean(guide.moderatedAt),
    updatedAt: guide.updatedAt.toISOString(),
    isAuthor: viewerId === guide.authorId,
    author: { name: a.name, handle: a.handle, image: a.image },
  };
}

export async function createGuide(
  authorId: string,
  data: { gameId: string; title: string; body: string },
): Promise<string> {
  if (!isValidGame(data.gameId)) throw new GameMetaError('UNKNOWN_GAME');
  const guide = await prisma.gameGuide.create({
    data: { authorId, gameId: data.gameId, title: data.title, body: data.body },
    select: { id: true },
  });
  return guide.id;
}

export const MAX_REVISIONS = 50;

export async function updateGuide(
  authorId: string,
  id: string,
  data: { title?: string; body?: string; note?: string },
): Promise<void> {
  const guide = await prisma.gameGuide.findUnique({
    where: { id },
    select: { authorId: true, body: true, moderatedAt: true },
  });
  if (!guide) throw new GameMetaError('NOT_FOUND');
  if (guide.authorId !== authorId) throw new GameMetaError('FORBIDDEN');
  // A removed guide cannot be edited, restored from its history or rewritten into a new version (s14-08).
  if (guide.moderatedAt) throw new GameMetaError(GAME_CONTENT_REMOVED);

  await prisma.$transaction(async (tx) => {
    // On a changed body, snapshot the previous revision (bounded to MAX_REVISIONS).
    if (data.body !== undefined && data.body !== guide.body) {
      await tx.gameGuideRevision.create({
        data: { guideId: id, body: guide.body, note: data.note ?? null },
      });
      const count = await tx.gameGuideRevision.count({ where: { guideId: id } });
      if (count > MAX_REVISIONS) {
        const oldest = await tx.gameGuideRevision.findMany({
          where: { guideId: id },
          orderBy: { createdAt: 'asc' },
          take: count - MAX_REVISIONS,
          select: { id: true },
        });
        await tx.gameGuideRevision.deleteMany({ where: { id: { in: oldest.map((o) => o.id) } } });
      }
    }
    await tx.gameGuide.update({
      where: { id },
      data: {
        ...(data.title !== undefined ? { title: data.title } : {}),
        ...(data.body !== undefined ? { body: data.body } : {}),
      },
    });
  });
}

export async function deleteGuide(authorId: string, id: string): Promise<void> {
  // A removed guide stays, so the takedown cannot be undone by deleting it (s14-08).
  const res = await prisma.gameGuide.deleteMany({ where: { id, authorId, moderatedAt: null } });
  if (res.count === 0) {
    const removed = await prisma.gameGuide.findFirst({ where: { id, authorId }, select: { moderatedAt: true } });
    throw new GameMetaError(removed?.moderatedAt ? GAME_CONTENT_REMOVED : 'NOT_FOUND');
  }
}

export async function publishGuide(
  authorId: string,
  id: string,
  published: boolean,
): Promise<void> {
  const before = await prisma.gameGuide.findFirst({
    where: { id, authorId },
    select: { gameId: true, published: true, moderatedAt: true },
  });
  if (before?.moderatedAt) throw new GameMetaError(GAME_CONTENT_REMOVED);
  const res = await prisma.gameGuide.updateMany({ where: { id, authorId, moderatedAt: null }, data: { published } });
  if (res.count === 0 || !before) throw new GameMetaError('NOT_FOUND');
  // A guide becoming public is news to the game's followers (its author is left out by the fan-out). Only the
  // change from draft to published counts, and the fan-out never notifies one guide twice. An author past the daily
  // fan-out budget publishes silently.
  if (published && !before.published && (await takeGuideFanout(authorId))) {
    await enqueueGameUpdateFanout({ kind: 'guide', gameId: before.gameId, guideId: id });
  }
}
