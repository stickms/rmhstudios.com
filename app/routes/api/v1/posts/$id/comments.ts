import { restrictionMessage } from '@/lib/moderation/restrictions.server';
import { createFileRoute } from '@tanstack/react-router';
import { prisma } from '@/lib/prisma.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { z } from 'zod';
import { withDeveloperApi, apiOptions } from '@/lib/api/with-developer-api.server';
import { apiAuthorSelect, serializeAuthor, parsePage, page } from '@/lib/api/serializers.server';
import { createComment } from '@/lib/social/engagement.server';
import { MAX_COMMENT_LENGTH } from '@/lib/rmhark-schema';
import { activeSanction } from '@/lib/communities/bans.server';
import { denyText } from '@/lib/communities/bans';
import { prepareComment } from '@/lib/feed/comment-gate.server';
import { recordModItem } from '@/lib/communities/automod.server';
import { refusalBody } from '@/lib/errors/codes';

/** The envelope's `type` for a community gate refusal, by status (the gate's own codes are not in the catalog). */
const REFUSAL_TYPE = {
  400: 'invalid_request_error',
  403: 'authorization_error',
  404: 'not_found_error',
} as const;

const bodySchema = z.object({
  content: z.string().min(1).max(MAX_COMMENT_LENGTH),
  parent_id: z.string().max(64).optional(),
});

/**
 * GET  /api/v1/posts/{id}/comments — top-level comments, newest first.
 * POST /api/v1/posts/{id}/comments — add a comment or threaded reply.
 */
export const Route = createFileRoute('/api/v1/posts/$id/comments')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),

      GET: ({ request, params }) =>
        withDeveloperApi(
          request,
          async ({ json, error, userId }) => {
            // Mirror the audience gate on GET /api/v1/posts/{id}: only the author
            // may read comments on a non-public post. Without this, a read:feed key
            // could enumerate comment threads + commenter identities on
            // FOLLOWERS/PRIVATE posts.
            const parent = await prisma.rMHark.findUnique({
              where: { id: params.id },
              select: { audience: true, userId: true, deletedAt: true, communityId: true },
            });
            // Same rule as every other comment read (deleted, audience, blocks).
            if (!(await canReadThread(parent, userId))) {
              return error('not_found', 'Post not found.', 404);
            }
            const { limit, cursor } = parsePage(new URL(request.url));
            const comments = await prisma.rMHarkComment.findMany({
              where: { rmheetId: params.id, parentId: null, deletedAt: null, ...(cursor ? { createdAt: { lt: new Date(cursor) } } : {}) },
              orderBy: { createdAt: 'desc' },
              take: limit,
              select: { id: true, content: true, createdAt: true, parentId: true, user: { select: apiAuthorSelect } },
            });
            const data = comments.map((c) => ({
              id: c.id, content: c.content, createdAt: c.createdAt, parentId: c.parentId, author: serializeAuthor(c.user),
            }));
            return json(page(data, limit, (c) => c.createdAt.toISOString()));
          },
          { scope: 'read:feed' }
        ),

      POST: ({ request, params }) =>
        withDeveloperApi(
          request,
          async ({ userId, json, error, requestId }) => {
            // A moderator's timeout on replying holds for a key too (s14-17).
            const restricted = await restrictionMessage(userId, 'comment');
            if (restricted) return error('feature_restricted', restricted, 403);

            const body = await request.json().catch(() => null);
            const parsed = bodySchema.safeParse(body);
            if (!parsed.success) return error('invalid_request', parsed.error.issues[0]?.message ?? 'Invalid request body', 400);

            // s06-01: a banned or timed-out member cannot comment on a community post with an API key either.
            const target = await prisma.rMHark.findUnique({
              where: { id: params.id },
              select: { communityId: true },
            });
            if (target?.communityId) {
              const sanction = await activeSanction(target.communityId, userId);
              if (sanction) return error('forbidden', denyText(sanction.kind, sanction.endsAt), 403);
            }

            // The same check the site's comment create runs: the thread is readable, the author's reply control
            // lets this account in, and a community post's comment passes the community gate (verification,
            // AutoMod hold / remove / flag). A key is not a way around any of them.
            const parentId = parsed.data.parent_id ?? null;
            const prepared = await prepareComment({ postId: params.id, userId, content: parsed.data.content, parentId });
            if (prepared.kind === 'not_found') return error('not_found', 'Post not found.', 404);
            if (prepared.kind === 'reply_limited') {
              return error('forbidden', refusalBody('POST_REPLY_LIMITED').error, 403);
            }
            if (prepared.kind === 'refused') {
              // The gate's own code and end time ride in the standard envelope, as on POST /api/v1/posts.
              return json(
                {
                  error: {
                    type: REFUSAL_TYPE[prepared.status],
                    code: prepared.body.code,
                    message: prepared.body.error,
                    request_id: requestId,
                    ...(prepared.body.endsAt !== undefined ? { endsAt: prepared.body.endsAt } : {}),
                  },
                },
                prepared.status,
              );
            }
            if (prepared.kind === 'removed') {
              return json(
                {
                  error: {
                    type: 'invalid_request_error',
                    code: 'automod_removed',
                    message: `Your comment was removed by this community's AutoMod rule "${prepared.ruleName}".`,
                    request_id: requestId,
                  },
                },
                422,
              );
            }
            // Held for the community's moderators: created only if one approves it.
            if (prepared.kind === 'held') return json({ status: 'held', id: prepared.itemId }, 202);

            const result = await createComment({ userId, postId: params.id, content: parsed.data.content, parentId });
            if (result.invalidParent) return error('invalid_request', 'parent_id is not a comment on this post.', 400);
            if (!result.found || !result.comment) return error('not_found', 'Post not found.', 404);
            const c = result.comment;
            if (prepared.target.communityId && prepared.flagRule) {
              await recordModItem({
                communityId: prepared.target.communityId,
                entityType: 'comment',
                entityId: c.id,
                postId: params.id,
                authorId: userId,
                action: 'flag',
                ruleName: prepared.flagRule,
                snapshot: c.content,
              }).catch((e) => console.error('automod queue error:', e));
            }
            return json({ id: c.id, content: c.content, createdAt: c.createdAt, parentId: c.parentId, author: serializeAuthor(c.user) }, 201);
          },
          { scope: 'write:comments', idempotent: true }
        ),
    },
  },
});
