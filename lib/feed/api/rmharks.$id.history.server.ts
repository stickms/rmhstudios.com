import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { prisma } from '@/lib/prisma.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { isExpired } from '@/lib/posts-plus/constants';
import { buildVersions } from '@/lib/feed/word-diff';
import { postHistoryApi } from '@/lib/feed/rmhark-actions.contract';

/**
 * GET /api/rmharks/:id/history — the post's public edit history (F23).
 *
 * Rules the spec is explicit about, all enforced here rather than in the
 * component:
 *
 *  1. **History follows the post's visibility.** It runs through the same
 *     `canReadThread` predicate the post's thread does (audience, private
 *     community, a blocked author), so a FOLLOWERS-only post's previous drafts
 *     are not a side door around the audience setting.
 *  2. **A deleted or expired post's history goes with it.** A tombstoned post
 *     404s here even though the `RMHarkEdit` rows physically survive until the
 *     cascade — otherwise "delete" would leave every earlier version readable,
 *     which is the opposite of what deleting means. An expired (posts-plus TTL)
 *     post is gone at read time, whether or not the sweep has run.
 *  3. **A paid post's history is paid too.** Every version carries the post's
 *     text (the last one IS the current text), so a viewer who has not unlocked
 *     it gets the same 403 `POST_LOCKED` the summary answers, before any edit
 *     row is read.
 *
 * The response is a version LIST, not a diff: diffing is pure and client-safe
 * (`lib/feed/word-diff.ts`), so the server ships text once and the reader's
 * browser renders whichever pair they are looking at.
 */
export const route = apiRoute('/api/rmharks/$id/history', {
  GET: implement(
    postHistoryApi,
    { auth: 'optional', rateLimit: 'read', label: 'GET /api/rmharks/$id/history' },
    async ({ params, userId }) => {
      const post = await prisma.rMHark.findUnique({
        where: { id: params.id },
        select: {
          id: true,
          userId: true,
          audience: true,
          communityId: true,
          content: true,
          createdAt: true,
          editedAt: true,
          deletedAt: true,
          expiresAt: true,
          unlockPrice: true,
          // Only the viewer's own unlock: what `isLocked` reads.
          unlocks: { where: { userId: userId ?? '' }, select: { id: true } },
        },
      });

      if (!post || isExpired(post.expiresAt)) {
        return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
      }
      if (
        !(await canReadThread(
          {
            userId: post.userId,
            audience: post.audience,
            deletedAt: post.deletedAt,
            communityId: post.communityId,
          },
          userId,
        ))
      ) {
        return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
      }
      // Paywall: the versions include the current body, so a locked viewer gets none of them.
      if (isLocked(post, userId)) {
        return Response.json({ ...refusalBody('POST_LOCKED') }, { status: 403 });
      }

      const edits = await prisma.rMHarkEdit.findMany({
        where: { rmheetId: post.id },
        orderBy: { createdAt: 'asc' },
        select: { content: true, createdAt: true },
      });

      const versions = buildVersions(
        {
          content: post.content,
          createdAt: post.createdAt.toISOString(),
          editedAt: post.editedAt ? post.editedAt.toISOString() : null,
        },
        edits.map((edit) => ({
          content: edit.content,
          createdAt: edit.createdAt.toISOString(),
        })),
      );

      return Response.json({ postId: post.id, versions });
    },
  ),
});
