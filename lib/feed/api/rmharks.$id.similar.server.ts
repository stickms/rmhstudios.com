import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { prisma } from '@/lib/prisma.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked, mapRmharksWithBoundedReactions, rmharkIncludeLite } from '@/lib/feed/map-feed-item.server';
import { rankSimilar, tokenize } from '@/lib/feed/similarity';
import { getHiddenAuthorIds } from '@/lib/moderation.server';
import { isExpired } from '@/lib/posts-plus/constants';
import { similarPostsApi } from '@/lib/feed/rmhark-actions.contract';

const NONE = { items: [] };

/**
 * GET /api/rmharks/$id/similar — posts topically similar to this one (TF-IDF cosine over a recent candidate pool).
 * Lexical "find similar".
 *
 * The source post's terms choose and rank the results, so they say something about its text. The source is therefore
 * gated like the post itself: a viewer who could not open it (audience, private community, a block, deleted or expired)
 * or has not unlocked a paid post gets the same empty list a missing post gets, so the endpoint is neither a search
 * oracle over hidden text nor an existence check. The candidates are only public, free, community-less posts.
 */
export const route = apiRoute('/api/rmharks/$id/similar', {
  GET: implement(
    similarPostsApi,
    { auth: 'optional', rateLimit: 'read', label: 'GET /api/rmharks/$id/similar' },
    async ({ params, userId }) => {
      const source = await prisma.rMHark.findUnique({
        where: { id: params.id },
        select: {
          userId: true,
          audience: true,
          communityId: true,
          content: true,
          deletedAt: true,
          expiresAt: true,
          unlockPrice: true,
          // Only the viewer's own unlock: what `isLocked` reads.
          unlocks: { where: { userId: userId ?? '' }, select: { id: true } },
        },
      });
      if (!source || isExpired(source.expiresAt) || !source.content.trim()) return Response.json(NONE);
      if (
        !(await canReadThread(
          {
            userId: source.userId,
            audience: source.audience,
            deletedAt: source.deletedAt,
            communityId: source.communityId,
          },
          userId,
        ))
      ) {
        return Response.json(NONE);
      }
      if (isLocked(source, userId)) return Response.json(NONE);

      // Pull a candidate pool that shares at least one salient term, then rank precisely in memory. Cheap and good
      // enough for short posts.
      const terms = tokenize(source.content).slice(0, 8);
      if (terms.length === 0) return Response.json(NONE);

      const hidden = await getHiddenAuthorIds(userId);
      const candidates = await prisma.rMHark.findMany({
        where: {
          id: { not: params.id },
          deletedAt: null,
          audience: 'PUBLIC',
          unlockPrice: null,
          communityId: null,
          ...(hidden.length ? { userId: { notIn: hidden } } : {}),
          OR: terms.map((t) => ({ content: { contains: t, mode: 'insensitive' as const } })),
        },
        orderBy: { createdAt: 'desc' },
        take: 200,
        include: rmharkIncludeLite(userId),
      });

      const ranked = rankSimilar(
        source.content,
        candidates.map((c) => ({ doc: c, text: c.content })),
        5,
      );

      return Response.json({
        items: await mapRmharksWithBoundedReactions(
          ranked.map((r) => r.doc),
          userId,
        ),
      });
    },
  ),
});
