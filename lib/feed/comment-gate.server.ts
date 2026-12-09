/**
 * The one check a new comment on a post passes before it is stored (server-only).
 *
 * The site's `POST /api/rmharks/:id/comment` and the developer API's `POST /api/v1/posts/{id}/comments` both call
 * `prepareComment`, so the two cannot drift: the thread must be readable (deleted, audience, private community, a
 * blocked author), the author's reply control (EVERYONE / FOLLOWING / MENTIONED) must let the commenter in, and a
 * community post's comment passes `gateCommunityContent` (ban or timeout, verification, AutoMod). An AutoMod removal
 * is logged and an AutoMod hold is filed in the mod queue here, because both store the same rows whoever asked; the
 * caller shapes its own answer and, on `allow`, creates the comment and files the flag.
 */
import { prisma } from '@/lib/prisma.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { canReplyToPost, type ReplyControl } from '@/lib/feed/reply-control.server';
import { gateCommunityContent, logRemoved } from '@/lib/communities/gate.server';
import { recordModItem } from '@/lib/communities/automod.server';
import { derivePostKind } from '@/lib/communities/automod';

/** The post a comment is allowed onto: what the caller needs after the comment is created. */
export interface CommentTarget {
  userId: string;
  replyControl: ReplyControl;
  communityId: string | null;
}

export type PreparedComment =
  /** Missing, or a thread the commenter may not read: answer as if the post does not exist. */
  | { kind: 'not_found' }
  /** The author's reply control leaves the commenter out (`POST_REPLY_LIMITED`). */
  | { kind: 'reply_limited' }
  /** The community gate refused it with this status and body (a ban or timeout, verification, an AutoMod deny). */
  | {
      kind: 'refused';
      status: 400 | 403 | 404;
      body: { error: string; code: string; endsAt?: string | null };
    }
  /** AutoMod removed it (already logged): nothing is stored. */
  | { kind: 'removed'; ruleName: string }
  /** AutoMod held it: the text waits in the mod queue as `itemId` and is created only if a mod approves it. */
  | { kind: 'held'; itemId: string }
  /** Create it. `flagRule` is a rule that flagged it for the mods, filed by the caller once the comment exists. */
  | { kind: 'allow'; target: CommentTarget; flagRule: string | null };

export async function prepareComment(args: {
  postId: string;
  userId: string;
  content: string;
  parentId: string | null;
}): Promise<PreparedComment> {
  const { postId, userId, content } = args;
  const target = await prisma.rMHark.findUnique({
    where: { id: postId },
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
  if (!target || !(await canReadThread(target, userId))) return { kind: 'not_found' };

  // The author's reply control (anti-harassment). The author can always reply to their own post.
  const mayReply = await canReplyToPost(
    {
      userId: target.userId,
      replyControl: target.replyControl as ReplyControl,
      content: target.content,
    },
    userId,
  );
  if (!mayReply) return { kind: 'reply_limited' };

  const allowed: CommentTarget = {
    userId: target.userId,
    replyControl: target.replyControl as ReplyControl,
    communityId: target.communityId,
  };
  if (!target.communityId) return { kind: 'allow', target: allowed, flagRule: null };

  // Community gate (s06-01 ban / timeout, S2 verification, N4 AutoMod) for comments on a community's posts.
  const gate = await gateCommunityContent({
    communityId: target.communityId,
    userId,
    target: 'comment',
    content,
    postKind: derivePostKind({ content }),
  });
  if (gate.kind === 'deny') {
    return {
      kind: 'refused',
      status: gate.status,
      body: { error: gate.error, code: gate.code, ...(gate.endsAt !== undefined ? { endsAt: gate.endsAt } : {}) },
    };
  }
  if (gate.kind === 'remove') {
    await logRemoved({
      communityId: target.communityId,
      entityType: 'comment',
      postId,
      authorId: userId,
      ruleName: gate.ruleName,
      content,
    });
    return { kind: 'removed', ruleName: gate.ruleName };
  }
  if (gate.kind === 'hold') {
    // A held comment does not exist yet: the text waits in the mod queue
    // and is created (with its notifications) only if a mod approves it.
    const itemId = await recordModItem({
      communityId: target.communityId,
      entityType: 'comment',
      entityId: null,
      postId,
      authorId: userId,
      action: 'hold',
      ruleName: gate.ruleName,
      snapshot: content,
      payload: { content: content.trim(), parentId: args.parentId },
    });
    return { kind: 'held', itemId };
  }
  return { kind: 'allow', target: allowed, flagRule: gate.flag ? gate.flag.ruleName : null };
}
