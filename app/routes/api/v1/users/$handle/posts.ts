import { createFileRoute } from '@tanstack/react-router';
import { prisma } from '@/lib/prisma.server';
import { withDeveloperApi, apiOptions } from '@/lib/api/with-developer-api.server';
import { apiAuthorSelect, parsePage, page, serializePublicPost } from '@/lib/api/serializers.server';
import { isHiddenAccount } from '@/lib/api/v1/feeds.server';
import { getBlockedAuthorIds } from '@/lib/moderation.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';

/**
 * GET /api/v1/users/{handle}/posts — a user's public posts, newest first.
 *
 * Same rules as every other v1 post read: a banned or deleted account, or one that blocked the key owner (or that
 * the key owner blocked), is a 404; and a priced post is for its author and for members who unlocked it, so a
 * locked one is left out (GET /api/v1/posts/{id} refuses it with a 403).
 */
export const Route = createFileRoute('/api/v1/users/$handle/posts')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),

      GET: ({ request, params }) =>
        withDeveloperApi(
          request,
          async ({ userId, json, error }) => {
            const handle = params.handle.replace(/^@/, '');
            const user = await prisma.user.findUnique({
              where: { handle },
              select: { id: true, banReason: true, bannedUntil: true, deletionScheduledAt: true },
            });
            if (!user || isHiddenAccount(user)) return error('not_found', 'User not found.', 404);
            if (user.id !== userId && (await getBlockedAuthorIds(userId)).includes(user.id)) {
              return error('not_found', 'User not found.', 404);
            }

            const { limit, cursor } = parsePage(new URL(request.url));
            const posts = await prisma.rMHark.findMany({
              where: {
                userId: user.id,
                deletedAt: null,
                audience: 'PUBLIC',
                communityId: null,
                // Locked posts are filtered in the query, so a page is still `limit` long and the cursor holds.
                ...(user.id !== userId
                  ? { OR: [{ unlockPrice: null }, { unlockPrice: { lte: 0 } }, { unlocks: { some: { userId } } }] }
                  : {}),
                ...(cursor ? { createdAt: { lt: new Date(cursor) } } : {}),
              },
              orderBy: { createdAt: 'desc' },
              take: limit,
              select: {
                id: true, userId: true, content: true, createdAt: true, likeCount: true, commentCount: true,
                repostCount: true, viewCount: true, imageUrls: true, imageAlts: true, gifUrl: true, gifAlt: true, isSensitive: true, contentWarning: true, pinnedCommentId: true,
                unlockPrice: true, unlocks: { where: { userId }, select: { id: true } },
                user: { select: apiAuthorSelect },
              },
            });
            // The query already leaves locked posts out; this is the same check the other v1 readers run. The
            // cursor comes from the rows read, so a dropped row never ends the pages early.
            const { nextCursor } = page(posts, limit, (p) => p.createdAt.toISOString());
            const data = posts.filter((p) => !isLocked(p, userId)).map((p) => serializePublicPost(p, userId));
            return json({ data, nextCursor });
          },
          { scope: 'read:users' }
        ),
    },
  },
});
