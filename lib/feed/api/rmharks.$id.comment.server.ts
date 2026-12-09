import { refusalBody } from '@/lib/errors/codes';
import { restrictionResponse } from '@/lib/moderation/restrictions.server';
import { REMOVED_REPLY_TEXT } from '@/lib/moderation/removed-text';
import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { createCommentSchema } from '@/lib/rmhark-schema';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { getActiveBan } from '@/lib/admin-audit.server';
import { createComment } from '@/lib/social/engagement.server';
import { groupReactions } from '@/lib/social/reactions';
import { canReadPostThread, canReadThread } from '@/lib/feed/audience.server';
import { canReplyToPost, type ReplyControl } from '@/lib/feed/reply-control.server';
import { decodeCursor, encodeCursor, keysetWhere, type FeedCursor } from '@/lib/feed/cursor';
import { gateCommunityContent, logRemoved } from '@/lib/communities/gate.server';
import { recordModItem } from '@/lib/communities/automod.server';
import { derivePostKind } from '@/lib/communities/automod';
import { looksHostile } from '@/lib/safety/reconsider.server';
import { noteReply } from '@/lib/safety/pile-on.server';
import { recordLinkDomains } from '@/lib/safety/link-risk.server';
import { supporterMarksFor } from '@/lib/creator/supporter-marks.server';

import { implement } from '@/lib/api/implement.server';
import { createCommentApi } from '@/lib/feed/rmhark-actions.contract';
/** Top-level comments returned per page (keyset-paginated, newest-first). */
const TOP_LEVEL_PAGE = 20;
/** Direct replies eagerly hydrated per parent; the rest load via `?parentId=`. */
const REPLY_CAP_PER_PARENT = 3;
/** Max reply-tree depth walked in one request (deeper via `?parentId=`). */
const MAX_TREE_DEPTH = 6;
/** Hard ceiling on parents expanded per request — bounds total reply queries. */
const MAX_EXPANDED_PARENTS = 80;
/** Page size for the lazy per-parent reply feed (`?parentId=&cursor=`). */
const REPLY_PAGE = 20;

/** Prisma `where` fragment for an ascending `(createdAt, id)` keyset — the order
 *  replies are shown in (oldest-first), used by the `?parentId=` reply feed. */
function ascKeysetWhere(cursor: FeedCursor | null): Record<string, unknown> {
  if (!cursor) return {};
  return {
    OR: [
      { createdAt: { gt: cursor.createdAt } },
      { createdAt: cursor.createdAt, id: { gt: cursor.id } },
    ],
  };
}

export const route = apiRoute('/api/rmharks/$id/comment', {
  GET: defineHandler({ auth: 'optional' }, async ({ request, params, userId }) => {
    const { id } = params;
    const url = new URL(request.url);
    const cursorParam = url.searchParams.get('cursor');
    const parentIdParam = url.searchParams.get('parentId');

    // Get current user for liked/reposted status

    // A viewer who cannot see the post cannot read its thread. 404, like a post
    // that does not exist, so the answer does not reveal that it does.
    if (!(await canReadPostThread(id, userId))) {
      return Response.json({ error: 'Not found' }, { status: 404 });
    }

    // Per-comment counts: `likeCount`/`replyCount` come from the denormalized
    // columns (maintained by the like/reply routes) so they never aggregate.
    // reposts/views have no denormalized column yet, but the query is now bounded
    // to one page of comments (+ capped replies), so their `_count` is bounded
    // too — the old handler ran these aggregates over EVERY comment on the post.
    const commentInclude = {
      user: { select: userDisplaySelect },
      _count: { select: { reposts: true, views: true } },
      reactions: { select: { emoji: true, userId: true } },
      ...(userId
        ? {
            likes: { where: { userId }, select: { id: true } },
            reposts: { where: { userId }, select: { id: true } },
          }
        : {}),
    } as const;

    type CommentRow = Awaited<ReturnType<typeof fetchComments>>[number];
    function fetchComments(where: Record<string, unknown>, take: number, desc: boolean) {
      return prisma.rMHarkComment.findMany({
        where: { rmheetId: id, ...where },
        orderBy: [
          { createdAt: desc ? ('desc' as const) : ('asc' as const) },
          { id: desc ? ('desc' as const) : ('asc' as const) },
        ],
        take,
        include: commentInclude,
      });
    }

    const resolveComment = (c: CommentRow) => {
      const isDeleted = !!c.deletedAt;
      const deletedMessage = c.deletedByAdmin
        ? REMOVED_REPLY_TEXT
        : '[This reply was deleted by the user]';

      return {
        id: c.id,
        content: isDeleted ? deletedMessage : c.content,
        createdAt: c.createdAt,
        updatedAt: c.updatedAt,
        rmheetId: c.rmheetId,
        parentId: c.parentId,
        userId: c.userId,
        user: resolveUser(c.user),
        likeCount: c.likeCount,
        repostCount: c._count.reposts,
        viewCount: c._count.views,
        // Denormalized direct-reply count — lets the client tell when a parent
        // has more replies than the (capped) set eagerly returned below.
        replyCount: c.replyCount,
        liked: userId ? ('likes' in c ? (c.likes as { id: string }[]).length > 0 : false) : false,
        reposted: userId
          ? 'reposts' in c
            ? (c.reposts as { id: string }[]).length > 0
            : false
          : false,
        deletedAt: c.deletedAt?.toISOString() || null,
        deletedByAdmin: c.deletedByAdmin,
        // X2: the post author folded this reply under "Hidden replies".
        hidden: c.hiddenAt != null,
        reactions: groupReactions(c.reactions, userId),
      };
    };

    type ResolvedComment = ReturnType<typeof resolveComment> & {
      replies: ResolvedComment[];
      /** Only ever `true`, and only on the post author's own response (sprint 14 #13). */
      supporter?: true;
    };

    // Supporter marks (sprint 14 #13): the post's author alone learns which repliers support them. Everyone else gets
    // no `supporter` key at all (not `false`), so two responses cannot be compared. One batched read per page, and
    // only when the viewer is the author with the switch on; this route declares no `cache:` and must stay uncached.
    const markSupporters = async (nodes: ResolvedComment[]) => {
      if (!userId || nodes.length === 0) return;
      const post = await prisma.rMHark.findUnique({ where: { id }, select: { userId: true } });
      if (!post || post.userId !== userId) return;
      const all: ResolvedComment[] = [];
      const walk = (list: ResolvedComment[]) => {
        for (const n of list) {
          all.push(n);
          walk(n.replies);
        }
      };
      walk(nodes);
      const marks = await supporterMarksFor(
        userId,
        post,
        all.map((n) => n.userId),
      );
      if (!marks) return;
      for (const n of all) if (marks.has(n.userId)) n.supporter = true;
    };

    // ── Lazy per-parent reply feed (`?parentId=&cursor=`) ────────────────────
    // A flat, keyset-paginated (oldest-first) page of one parent's direct
    // replies — the "load more replies" seam. Returns the same array-of-comments
    // shape; `X-Next-Cursor` carries the next page token.
    if (parentIdParam) {
      const replies = await fetchComments(
        { parentId: parentIdParam, ...ascKeysetWhere(decodeCursor(cursorParam)) },
        REPLY_PAGE,
        false,
      );
      const nodes: ResolvedComment[] = replies.map((c) => ({
        ...resolveComment(c),
        replies: [],
      }));
      await markSupporters(nodes);
      const last = replies[replies.length - 1];
      const nextCursor =
        replies.length === REPLY_PAGE && last ? encodeCursor(last.createdAt, last.id) : null;
      return Response.json(nodes, {
        headers: nextCursor ? { 'X-Next-Cursor': nextCursor } : {},
      });
    }

    // ── Top-level page (keyset, newest-first) ────────────────────────────────
    const roots = await fetchComments(
      { parentId: null, ...keysetWhere(decodeCursor(cursorParam)) },
      TOP_LEVEL_PAGE,
      true,
    );
    const rootNodes: ResolvedComment[] = roots.map((c) => ({
      ...resolveComment(c),
      replies: [],
    }));

    // Bounded breadth-first hydration of nested replies: each parent gets at most
    // REPLY_CAP_PER_PARENT direct replies (a DB-level `take`, so no single parent
    // can hog the budget), and the whole walk is capped by depth and total
    // parents expanded. A 100k-comment thread can therefore never fetch more than
    // a small bounded slice; truncated/deeper replies load via `?parentId=`.
    let frontier = rootNodes;
    let depth = 0;
    let expanded = 0;
    while (frontier.length > 0 && depth < MAX_TREE_DEPTH && expanded < MAX_EXPANDED_PARENTS) {
      const batch = frontier.slice(0, MAX_EXPANDED_PARENTS - expanded);
      expanded += batch.length;
      // One id-window query caps each parent to REPLY_CAP_PER_PARENT replies
      // (ROW_NUMBER per parent), then ONE hydrate with the full include —
      // replacing up to MAX_EXPANDED_PARENTS per-parent queries per level with 2
      // (perf audit §2.5). A parent's deeper/truncated replies still load via
      // `?parentId=`. Only ids come from raw SQL, so the include isn't duplicated.
      const batchIds = batch.map((parent) => parent.id);
      const cappedIdRows = await prisma.$queryRaw<{ id: string }[]>(Prisma.sql`
          SELECT id FROM (
            SELECT id, ROW_NUMBER() OVER (
              PARTITION BY "parentId" ORDER BY "createdAt" ASC, id ASC
            ) AS rn
            FROM "rmheet_comment"
            WHERE "rmheetId" = ${id} AND "parentId" IN (${Prisma.join(batchIds)})
          ) t WHERE t.rn <= ${REPLY_CAP_PER_PARENT}
        `);
      const cappedIds = cappedIdRows.map((r) => r.id);
      const replyRows = cappedIds.length
        ? await prisma.rMHarkComment.findMany({
            where: { id: { in: cappedIds } },
            orderBy: [{ createdAt: 'asc' as const }, { id: 'asc' as const }],
            include: commentInclude,
          })
        : [];
      // Group the hydrated replies by parent, preserving ascending order.
      const repliesByParent = new Map<string, CommentRow[]>();
      for (const rep of replyRows) {
        const key = rep.parentId ?? '';
        const list = repliesByParent.get(key) ?? [];
        list.push(rep);
        repliesByParent.set(key, list);
      }
      const next: ResolvedComment[] = [];
      for (const parent of batch) {
        for (const rep of repliesByParent.get(parent.id) ?? []) {
          const node: ResolvedComment = { ...resolveComment(rep), replies: [] };
          parent.replies.push(node);
          next.push(node);
        }
      }
      frontier = next;
      depth++;
    }

    await markSupporters(rootNodes);

    const lastRoot = roots[roots.length - 1];
    const nextCursor =
      roots.length === TOP_LEVEL_PAGE && lastRoot
        ? encodeCursor(lastRoot.createdAt, lastRoot.id)
        : null;

    // Body stays a bare array of top-level comments (unchanged client contract);
    // the cursor is additive via a response header so existing consumers that
    // read the array still work.
    return Response.json(rootNodes, {
      headers: nextCursor ? { 'X-Next-Cursor': nextCursor } : {},
    });
  }),
  // `idempotent: true` — the offline outbox (B10) may queue and replay a
  // comment, so the write is deduplicated by `Idempotency-Key`. The wrapper
  // consumes the body to hash it, which is why validation moved to `body:`:
  // a second `request.json()` in the handler would throw on a used stream.
  POST: implement(
    createCommentApi,
    { body: createCommentSchema, verboseValidationErrors: true, idempotent: true },
    async ({ request, params, session, body: input }) => {
      const ban = await getActiveBan(session.user.id);
      if (ban) {
        return Response.json(
          { error: `Your account is suspended${ban.reason ? `: ${ban.reason}` : ''}` },
          { status: 403 },
        );
      }
      const restricted = await restrictionResponse(session.user.id, 'comment');
      if (restricted) return restricted;

      const ip = getClientIp(request);
      const { allowed, retryAfter } = rateLimit(ip, {
        limit: 10,
        windowMs: 60_000,
        prefix: 'rmhark-comment',
      });
      if (!allowed) {
        return Response.json(
          { error: 'Too many requests' },
          { status: 429, headers: { 'Retry-After': String(retryAfter) } },
        );
      }

      const { id } = params;

      // Enforce the author's reply control (anti-harassment). The author can
      // always reply to their own post.
      const target = await prisma.rMHark.findUnique({
        where: { id },
        select: {
          userId: true,
          replyControl: true,
          content: true,
          communityId: true,
          audience: true,
          deletedAt: true,
        },
      });
      // Visibility first: reply-control / community answers below would otherwise
      // confirm that a post the viewer cannot see exists.
      if (!target || !(await canReadThread(target, session.user.id))) {
        return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
      }
      const mayReply = await canReplyToPost(
        {
          userId: target.userId,
          replyControl: target.replyControl as ReplyControl,
          content: target.content,
        },
        session.user.id,
      );
      if (!mayReply) {
        return Response.json(
          { ...refusalBody('POST_REPLY_LIMITED') },
          { status: 403 },
        );
      }

      // Community gate (S2 verification, N4 AutoMod) for comments on a
      // community's posts.
      let flagRule: string | null = null;
      if (target.communityId) {
        const gate = await gateCommunityContent({
          communityId: target.communityId,
          userId: session.user.id,
          target: 'comment',
          content: input.content,
          postKind: derivePostKind({ content: input.content }),
        });
        if (gate.kind === 'deny') {
          return Response.json(
            { error: gate.error, code: gate.code, ...(gate.endsAt !== undefined ? { endsAt: gate.endsAt } : {}) },
            { status: gate.status },
          );
        }
        if (gate.kind === 'remove') {
          await logRemoved({
            communityId: target.communityId,
            entityType: 'comment',
            postId: id,
            authorId: session.user.id,
            ruleName: gate.ruleName,
            content: input.content,
          });
          return Response.json(
            {
              error: `Your comment was removed by this community's AutoMod rule "${gate.ruleName}".`,
              code: 'automod_removed',
            },
            { status: 422 },
          );
        }
        if (gate.kind === 'hold') {
          // A held comment does not exist yet: the text waits in the mod queue
          // and is created (with its notifications) only if a mod approves it.
          const itemId = await recordModItem({
            communityId: target.communityId,
            entityType: 'comment',
            entityId: null,
            postId: id,
            authorId: session.user.id,
            action: 'hold',
            ruleName: gate.ruleName,
            snapshot: input.content,
            payload: { content: input.content.trim(), parentId: input.parentId ?? null },
          });
          const author = await prisma.user.findUnique({
            where: { id: session.user.id },
            select: userDisplaySelect,
          });
          return Response.json(
            {
              id: `held_${itemId}`,
              content: input.content.trim(),
              createdAt: new Date().toISOString(),
              updatedAt: new Date().toISOString(),
              rmheetId: id,
              parentId: input.parentId ?? null,
              userId: session.user.id,
              user: author ? resolveUser(author) : undefined,
              likeCount: 0,
              repostCount: 0,
              viewCount: 0,
              replyCount: 0,
              liked: false,
              reposted: false,
              replies: [],
              deletedAt: null,
              deletedByAdmin: false,
              reactions: [],
              pending: true,
              held: true,
            },
            { status: 201 },
          );
        }
        if (gate.kind === 'allow' && gate.flag) flagRule = gate.flag.ruleName;
      }

      // S1: one soft "review before posting?" for replies triage reads as
      // hostile. Skipped when AI is off/slow; resending with the confirm
      // flag always posts.
      if (!input.confirmReconsider && (await looksHostile(input.content, session.user.id))) {
        return Response.json(
          {
            code: 'reconsider',
            error: 'This reply may come across as hostile. Review it before posting?',
          },
          { status: 409 },
        );
      }

      // Delegate to the shared engagement service (counters, SSE, notifications,
      // mention fan-out, XP, quests, achievements, and webhooks all live there).
      const result = await createComment({
        userId: session.user.id,
        postId: id,
        content: input.content,
        parentId: input.parentId ?? null,
      });
      if (result.invalidParent) {
        // The reply names a parent that is not a comment on this post.
        return Response.json({ ...refusalBody('NOT_FOUND') }, { status: 404 });
      }
      if (!result.found || !result.comment) {
        return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
      }
      const comment = result.comment;

      await recordLinkDomains(input.content);

      // S7: cheap burst counter; trips at most once per post.
      void noteReply({
        postId: id,
        authorId: target.userId,
        replierId: session.user.id,
        replyControl: target.replyControl as ReplyControl,
      });

      if (target.communityId && flagRule) {
        await recordModItem({
          communityId: target.communityId,
          entityType: 'comment',
          entityId: comment.id,
          postId: id,
          authorId: session.user.id,
          action: 'flag',
          ruleName: flagRule,
          snapshot: comment.content,
        }).catch((e) => console.error('automod queue error:', e));
      }

      // Maintain the parent comment's denormalized reply tally when this is a
      // reply. Atomic column increment (best-effort — the counter is reconciled
      // out-of-band, so a rare failure here must not fail the reply itself).
      // Scoped to this post, like the parent check in createComment.
      if (input.parentId) {
        await prisma.rMHarkComment
          .updateMany({
            where: { id: input.parentId, rmheetId: id },
            data: { replyCount: { increment: 1 } },
          })
          .catch(() => {});
      }

      return Response.json(
        {
          ...comment,
          user: resolveUser(comment.user),
          likeCount: 0,
          repostCount: 0,
          viewCount: 0,
          liked: false,
          reposted: false,
          replies: [],
          deletedAt: null,
          deletedByAdmin: false,
          reactions: [],
        },
        { status: 201 },
      );
    },
  ),
});
