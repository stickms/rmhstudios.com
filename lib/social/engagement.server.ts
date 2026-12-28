/**
 * Canonical social mutations (like, comment, bookmark, follow, post create /
 * delete) with all their side effects — denormalized counters, SSE broadcasts,
 * notifications, XP, quests, achievements, and webhook emission.
 *
 * This is the single source of truth used by BOTH the in-app web routes and the
 * developer API, so the two can never drift. Functions return data (never
 * Responses); callers shape the HTTP response. They are best-effort about
 * gamification/notification side effects (those never block the core action).
 */

import { QOTD_POST_KIND } from '@/lib/posts-plus/qotd-thread';
import { afterQotdAnswer } from '@/lib/posts-plus/qotd-checkin.server';
import { recordTombstone } from '@/lib/sync/tombstones.server';
import { normalizeExplanation, quizAnswerOptionId } from '@/lib/feed/quiz-poll';
import { previewTextFor } from '@/lib/feed/content-warning';
import { prisma } from '@/lib/prisma.server';
import { feedEventBus } from '@/lib/feed-sse';
import { createNotification, removeNotification } from '@/lib/notifications.server';
import { notifyMentions } from '@/lib/feed/notify-mentions.server';
import { postConversationKey } from '@/lib/feed/conversation-controls.server';
import { progressAchievement } from '@/lib/achievements/engine.server';
import { enqueueProgression } from '@/lib/social/engagement-effects.server';
import { resolveMediaForPost } from '@/lib/media/attach.server';
import { userDisplaySelect } from '@/lib/user-display';
import { canReadThread } from '@/lib/feed/audience.server';
import { countsHiddenFrom } from '@/lib/feed/quiet-counts';
import { invalidateFollowingIds } from '@/lib/social/follow-graph.server';
import { invalidateAudience, recordFollowEvent } from '@/lib/social/follow-events.server';
import type { RMHarkAudience } from '@/lib/db/schema/tables';

function postLink(handle: string | null | undefined, userId: string, postId: string): string {
  return `/u/${handle ?? userId}/post/${postId}`;
}

// ─── Likes ───────────────────────────────────────────────────────────────

export interface LikeResult {
  ok: boolean;
  /** False when the target post does not exist. */
  found: boolean;
  liked: boolean;
  /**
   * Absent when the caller can no longer read the post (an undo must not reveal its count); `null` when the
   * post's author hides their counts from this caller (lib/feed/quiet-counts).
   */
  likeCount?: number | null;
}

/**
 * Set the like state of a post to `liked` for `userId`. Idempotent: a no-op when
 * already in the requested state. Returns the resulting like state + count.
 */
export function setPostLike(userId: string, postId: string, liked: boolean): Promise<LikeResult> {
  return applyPostLike(userId, postId, liked);
}

/** `desired === 'toggle'` flips whatever the single read of the viewer's like row finds. */
async function applyPostLike(
  userId: string,
  postId: string,
  desired: boolean | 'toggle',
): Promise<LikeResult> {
  // The post row and the viewer's existing like are independent lookups — fetch
  // them together instead of serially on the highest-traffic write path.
  const [post, existing] = await Promise.all([
    prisma.rMHark.findUnique({
      where: { id: postId },
      select: {
        userId: true,
        threadRootId: true,
        content: true,
        contentWarning: true,
        likeCount: true,
        audience: true,
        communityId: true,
        deletedAt: true,
        user: { select: { handle: true, profile: { select: { hideCountsOnMine: true } } } },
      },
    }),
    prisma.rMHarkLike.findUnique({ where: { rmheetId_userId: { rmheetId: postId, userId } } }),
  ]);
  if (!post) return { ok: false, found: false, liked: false, likeCount: 0 };
  const liked = desired === 'toggle' ? !existing : desired;
  // The caller is liking someone else's post: a hidden author's number is not theirs to learn from this reply.
  const quiet = countsHiddenFrom(post.userId, post.user?.profile?.hideCountsOnMine, userId);
  const shownCount = (n: number | undefined) => (quiet ? null : n);

  // Already in the requested state — no-op.
  // The count is only returned for a post the caller can still read.
  if ((liked && existing) || (!liked && !existing)) {
    const readable = await canReadThread(post, userId);
    return { ok: true, found: true, liked, likeCount: readable ? shownCount(post.likeCount) : undefined };
  }

  if (liked) {
    // Liking needs a readable post (unliking, below, stays allowed so an old like can
    // always be removed). 404, same as a missing post.
    if (!(await canReadThread(post, userId))) {
      return { ok: false, found: false, liked: false, likeCount: 0 };
    }
    const [, updated] = await prisma.$transaction([
      prisma.rMHarkLike.create({ data: { rmheetId: postId, userId } }),
      prisma.rMHark.update({
        where: { id: postId },
        data: { likeCount: { increment: 1 } },
        select: { likeCount: true },
      }),
    ]);
    feedEventBus.publishPostEngagement(postId, {
      type: 'rmhark.liked',
      rmharkId: postId,
      payload: { id: postId, likeCount: updated.likeCount },
      timestamp: new Date().toISOString(),
    });
    // Fire-and-forget: the recipient learns about this over their own
    // notification channel, so the liker's response must not wait on it.
    // Awaiting it added three serial queries (preference read + unread-dedupe
    // findFirst + create/update) to the site's highest-frequency write, and the
    // like button is optimistic on the client anyway. `createNotification`
    // swallows its own errors, so nothing escapes here.
    void createNotification({
      userId: post.userId,
      actorId: userId,
      type: 'LIKE',
      entityType: 'rmhark',
      entityId: postId,
      preview: previewTextFor(post),
      link: postLink(post.user?.handle, post.userId, postId),
      dedupeUnread: true,
      conversationKey: postConversationKey({ id: postId, threadRootId: post.threadRootId }),
    });
    // Liking your own post earns nothing: it would be an XP and quest faucet nobody else has to take part in.
    const selfLike = post.userId === userId;
    void enqueueProgression({
      actorId: userId,
      achievement: 'social.first_like_given',
      ...(selfLike
        ? {}
        : {
            xp: 5,
            // An unlike and a re-like must not pay twice (`claimSocialXp`).
            xpOnce: { kind: 'like' as const, targetId: postId },
            questKey: 'like_given' as const,
          }),
      webhook: { event: 'like.created', data: { postId } },
    });
    return { ok: true, found: true, liked: true, likeCount: shownCount(updated.likeCount) };
  }

  const [, updated] = await prisma.$transaction([
    prisma.rMHarkLike.delete({ where: { id: existing!.id } }),
    prisma.rMHark.update({
      where: { id: postId },
      data: { likeCount: { decrement: 1 } },
      select: { likeCount: true },
    }),
  ]);
  feedEventBus.publishPostEngagement(postId, {
    type: 'rmhark.unliked',
    rmharkId: postId,
    payload: { id: postId, likeCount: updated.likeCount },
    timestamp: new Date().toISOString(),
  });
  // Same as the like path — the unlike response does not depend on the retraction.
  void removeNotification({
    userId: post.userId,
    actorId: userId,
    type: 'LIKE',
    entityType: 'rmhark',
    entityId: postId,
  });
  // Removing your own like always works; the count only goes back for a readable post.
  const readable = await canReadThread(post, userId);
  return { ok: true, found: true, liked: false, likeCount: readable ? shownCount(updated.likeCount) : undefined };
}

/** Toggle a like (used by the in-app web route). */
export async function togglePostLike(userId: string, postId: string): Promise<LikeResult> {
  // perf: this used to read the like row here and then again inside setPostLike;
  // the toggle now resolves its direction from setPostLike's own (single) read.
  return applyPostLike(userId, postId, 'toggle');
}

// ─── Comments ──────────────────────────────────────────────────────────────

export type CommentWithUser = Awaited<ReturnType<typeof createCommentRow>>;

function createCommentRow(data: {
  content: string;
  rmheetId: string;
  userId: string;
  parentId: string | null;
}) {
  return prisma.rMHarkComment.create({ data, include: { user: { select: userDisplaySelect } } });
}

export interface CreateCommentResult {
  ok: boolean;
  found: boolean;
  /**
   * The post exists and is readable, but `parentId` names no comment on it. A
   * reply's parent always belongs to the same post: an id from another thread
   * would notify that comment's author (whoever they block) and bump its count.
   */
  invalidParent?: boolean;
  comment?: CommentWithUser;
}

/** Create a comment (or threaded reply) with all notifications + progression. */
export async function createComment(args: {
  userId: string;
  postId: string;
  content: string;
  parentId?: string | null;
}): Promise<CreateCommentResult> {
  const { userId, postId } = args;
  const content = args.content.trim();

  // One read up front for both the existence guard AND the notification target
  // (author id + handle). Previously the same row was read three times per
  // comment: an existence check, a redundant count re-read, and this author read.
  const post = await prisma.rMHark.findUnique({
    where: { id: postId },
    select: {
      id: true,
      userId: true,
      threadRootId: true,
      audience: true,
      communityId: true,
      deletedAt: true,
      kind: true,
      user: { select: { handle: true } },
    },
  });
  // A thread the author cannot read cannot be written to either (404, same as missing).
  if (!post || !(await canReadThread(post, userId))) return { ok: false, found: false };

  // The parent of a reply must be a comment on this same post. Read once here and
  // reused below as the REPLY notification's target.
  let parent: { userId: string } | null = null;
  if (args.parentId) {
    parent = await prisma.rMHarkComment.findFirst({
      where: { id: args.parentId, rmheetId: postId },
      select: { userId: true },
    });
    if (!parent) return { ok: false, found: true, invalidParent: true };
  }

  // The transaction's update already returns the incremented count — capture it
  // instead of issuing a separate findUnique afterward.
  const [comment, updated] = await prisma.$transaction([
    createCommentRow({ content, rmheetId: postId, userId, parentId: args.parentId ?? null }),
    prisma.rMHark.update({
      where: { id: postId },
      data: { commentCount: { increment: 1 } },
      select: { commentCount: true },
    }),
  ]);

  // A reply to the day's question is the day's streak check-in (lib/posts-plus/qotd-checkin.server.ts).
  if (post.kind === QOTD_POST_KIND) void afterQotdAnswer(userId);

  feedEventBus.publishPostEngagement(postId, {
    type: 'rmhark.commented',
    rmharkId: postId,
    payload: { id: postId, commentCount: updated.commentCount },
    timestamp: new Date().toISOString(),
  });

  // Notifications (best-effort) — deferred as a unit. This block is the bulk of
  // the comment endpoint's cost: up to two notification
  // chains (each a preference read + unread-dedupe findFirst + insert), and
  // mention resolution, all serial. Nothing below it reads their results and the
  // comment is already committed and broadcast on the feed bus above, so the
  // author's response no longer waits for any of it. Everything it needs is
  // already in scope, so the closure issues no extra reads of its own.
  void (async () => {
    try {
      const link = postLink(post.user?.handle, post.userId, postId);
      // Each member's mute / Mentions only for this conversation is applied inside createNotification.
      const conversationKey = postConversationKey(post);
      let parentAuthorId: string | null = null;
      if (parent) {
        parentAuthorId = parent.userId;
        await createNotification({
          userId: parent.userId,
          actorId: userId,
          type: 'REPLY',
          entityType: 'comment',
          entityId: comment.id,
          preview: content,
          link,
          conversationKey,
          // A direct reply to their reply: it addresses them, so Mentions only still lets it through.
          addressed: true,
        });
      }
      if (post.userId !== parentAuthorId) {
        await createNotification({
          userId: post.userId,
          actorId: userId,
          type: 'COMMENT',
          entityType: 'rmhark',
          entityId: postId,
          preview: content,
          link,
          conversationKey,
        });
      }
      await notifyMentions({
        content: comment.content,
        author: {
          id: comment.user.id,
          name: comment.user.name ?? null,
          image: comment.user.image ?? null,
          handle: comment.user.handle ?? null,
        },
        postId,
        entityType: 'comment',
        entityId: comment.id,
        link,
        timestamp: comment.createdAt.toISOString(),
      });
    } catch (e) {
      console.error('comment notification error:', e);
    }
  })();

  void enqueueProgression({
    actorId: userId,
    achievement: 'social.first_comment',
    xp: 10,
    questKey: 'comment',
    webhook: { event: 'comment.created', data: { postId, commentId: comment.id } },
  });

  return { ok: true, found: true, comment };
}

// ─── Bookmarks ─────────────────────────────────────────────────────────────

export interface BookmarkResult {
  ok: boolean;
  found: boolean;
  bookmarked: boolean;
}

/**
 * Set the bookmark state of a post idempotently.
 *
 * A bookmark IS a save with `entityType: 'rmhark'`. It used to be its own
 * table, so a post could be bookmarked and saved independently into two lists
 * on two pages that did not know about each other; the rows were folded into
 * `saved_item` by the 20260803210000 migration. The bookmark button is kept as
 * its own verb because it is one tap with no folder picker — the folder stays
 * null and the item lands in the default "Saved".
 */
export async function setBookmark(
  userId: string,
  postId: string,
  bookmarked: boolean,
): Promise<BookmarkResult> {
  const existing = await prisma.savedItem.findUnique({
    where: { userId_entityType_entityId: { userId, entityType: 'rmhark', entityId: postId } },
    select: { id: true },
  });

  if (bookmarked && existing) return { ok: true, found: true, bookmarked: true };
  if (!bookmarked && !existing) return { ok: true, found: true, bookmarked: false };

  if (bookmarked) {
    const post = await prisma.rMHark.findUnique({
      where: { id: postId },
      select: { userId: true, audience: true, communityId: true, deletedAt: true },
    });
    // Saving needs a readable post; removing a bookmark (below) stays allowed.
    if (!post || !(await canReadThread(post, userId))) {
      return { ok: false, found: false, bookmarked: false };
    }
    // Not `addSave`: that upsert would move an already-saved post out of the
    // folder its owner filed it in. A bookmark press must never re-file.
    await prisma.savedItem.create({
      data: { userId, entityType: 'rmhark', entityId: postId, folderId: null },
    });
    void enqueueProgression({
      actorId: userId,
      achievement: 'social.first_bookmark',
      questKey: 'bookmark',
      webhook: { event: 'bookmark.created', data: { postId } },
    });
    return { ok: true, found: true, bookmarked: true };
  }

  await prisma.$transaction(async (tx) => {
    const { count } = await tx.savedItem.deleteMany({ where: { id: existing!.id, userId } });
    if (count > 0) await recordTombstone(tx, userId, 'bookmark', postId);
  });
  return { ok: true, found: true, bookmarked: false };
}

/** Toggle a bookmark (used by the in-app web route). */
export async function toggleBookmark(userId: string, postId: string): Promise<BookmarkResult> {
  const existing = await prisma.savedItem.findUnique({
    where: { userId_entityType_entityId: { userId, entityType: 'rmhark', entityId: postId } },
    select: { id: true },
  });
  return setBookmark(userId, postId, !existing);
}

// ─── Follows ─────────────────────────────────────────────────────────────

export interface FollowResult {
  ok: boolean;
  found: boolean;
  following: boolean;
  selfFollow?: boolean;
  /** A block, in either direction, stands between the two members: no new follow edge. */
  blocked?: boolean;
}

async function applyFollow(args: {
  followerId: string;
  followingId: string;
  following: boolean;
  followerHandle?: string | null;
  /** False re-creates the edge without telling the followed member (an undo). Default true. */
  notify?: boolean;
}): Promise<FollowResult> {
  const { followerId, followingId, following, notify = true } = args;
  if (followerId === followingId)
    return { ok: false, found: true, following: false, selfFollow: true };

  const target = await prisma.user.findUnique({ where: { id: followingId }, select: { id: true } });
  if (!target) return { ok: false, found: false, following: false };

  const existing = await prisma.follow.findUnique({
    where: { followerId_followingId: { followerId, followingId } },
    select: { id: true },
  });

  if (following && existing) return { ok: true, found: true, following: true };
  if (!following && !existing) return { ok: true, found: true, following: false };

  if (following) {
    // Blocking removes the follows both ways; a follow request must not put the edge back. Every gate that reads a
    // follow edge as consent (party invites, presence, followers-only posts) relies on that.
    const block = await prisma.userBlock.findFirst({
      where: {
        OR: [
          { blockerId: followerId, blockedId: followingId },
          { blockerId: followingId, blockedId: followerId },
        ],
      },
      select: { blockerId: true },
    });
    if (block) return { ok: false, found: true, following: false, blocked: true };

    // One transaction keeps all four writes atomic: the edge, the followed
    // user's follower count, the follower's own following count, and the follow-log
    // event (so the audience view can never disagree with the graph). Reuse the
    // returned followerCount for achievement progress (avoids a follow.count).
    const [, followedRow] = await prisma.$transaction([
      prisma.follow.create({ data: { followerId, followingId } }),
      prisma.user.update({
        where: { id: followingId },
        data: { followerCount: { increment: 1 } },
        select: { followerCount: true },
      }),
      prisma.user.update({
        where: { id: followerId },
        data: { followingCount: { increment: 1 } },
        select: { id: true },
      }),
      recordFollowEvent(prisma, { followerId, followingId, kind: 'follow' }),
    ]);
    const { followerCount } = followedRow;
    invalidateAudience(followingId);
    // The follower's cached follow graph is now stale — drop it so their next
    // feed/sidebar read reflects the new follow immediately.
    invalidateFollowingIds(followerId);
    if (notify) {
      void createNotification({
        userId: followingId,
        actorId: followerId,
        type: 'FOLLOW',
        entityType: 'user',
        entityId: followerId,
        link: `/u/${args.followerHandle ?? followerId}`,
        dedupeUnread: true,
      });
    }
    // Three serial upserts against the *followed* user's achievement rows. They
    // are derived state that nothing in the response depends on, so they run
    // after it instead of in front of it (same treatment as enqueueProgression
    // below). `followerCount` is already resolved, so the deferred closure needs
    // no further reads.
    void (async () => {
      try {
        await progressAchievement(followingId, 'social.first_follower', {
          setProgress: followerCount,
        });
        await progressAchievement(followingId, 'social.followers_50', {
          setProgress: followerCount,
        });
        await progressAchievement(followingId, 'social.followers_500', {
          setProgress: followerCount,
        });
      } catch (e) {
        console.error('follow achievement error:', e);
      }
    })();
    void enqueueProgression({
      actorId: followerId,
      xp: 5,
      // An unfollow and a re-follow must not pay twice (`claimSocialXp`).
      xpOnce: { kind: 'follow', targetId: followingId },
      questKey: 'follow',
      webhook: { event: 'follow.created', data: { followingId } },
    });
    return { ok: true, found: true, following: true };
  }

  // Remove the edge and keep both denormalized counters in sync (never below
  // zero), atomically: the followed user's follower count, the follower's
  // own following count, and the follow-log event.
  await prisma.$transaction([
    prisma.follow.delete({ where: { followerId_followingId: { followerId, followingId } } }),
    prisma.user.updateMany({
      where: { id: followingId, followerCount: { gt: 0 } },
      data: { followerCount: { decrement: 1 } },
    }),
    prisma.user.updateMany({
      where: { id: followerId, followingCount: { gt: 0 } },
      data: { followingCount: { decrement: 1 } },
    }),
    recordFollowEvent(prisma, { followerId, followingId, kind: 'unfollow' }),
  ]);
  invalidateFollowingIds(followerId);
  invalidateAudience(followingId);
  void removeNotification({
    userId: followingId,
    actorId: followerId,
    type: 'FOLLOW',
    entityType: 'user',
    entityId: followerId,
  });
  void enqueueProgression({
    actorId: followerId,
    webhook: { event: 'follow.deleted', data: { followingId } },
  });
  return { ok: true, found: true, following: false };
}

/** Follow a user idempotently. */
export function followUser(args: {
  followerId: string;
  followingId: string;
  followerHandle?: string | null;
  notify?: boolean;
}): Promise<FollowResult> {
  return applyFollow({ ...args, following: true });
}

/** Unfollow a user idempotently. */
export function unfollowUser(args: {
  followerId: string;
  followingId: string;
}): Promise<FollowResult> {
  return applyFollow({ ...args, following: false });
}

/** Toggle follow (used by the in-app web route). */
export async function toggleFollow(args: {
  followerId: string;
  followingId: string;
  followerHandle?: string | null;
}): Promise<FollowResult> {
  if (args.followerId === args.followingId)
    return { ok: false, found: true, following: false, selfFollow: true };
  const existing = await prisma.follow.findUnique({
    where: {
      followerId_followingId: { followerId: args.followerId, followingId: args.followingId },
    },
    select: { id: true },
  });
  return applyFollow({ ...args, following: !existing });
}

// ─── Posts ─────────────────────────────────────────────────────────────────

export interface CreatePostResult {
  ok: boolean;
  error?: string;
  post?: { id: string; content: string; audience: RMHarkAudience; createdAt: Date };
}

/**
 * Create a post on behalf of `userId`, optionally attaching pre-uploaded media.
 * Awards XP, progresses quests, and emits `post.created`. Shared by the API.
 */
export async function createPost(args: {
  userId: string;
  content: string;
  audience?: RMHarkAudience;
  mediaIds?: string[];
  /** A poll on the post (developer API); a quiz names its answer by position (s07-19). */
  poll?: {
    question: string;
    options: string[];
    multiSelect?: boolean;
    durationHours?: number;
    quiz?: boolean;
    correctIndex?: number;
    explanation?: string;
  };
}): Promise<CreatePostResult> {
  const { userId } = args;
  const content = args.content.trim();
  const mediaIds = args.mediaIds ?? [];

  const post = await prisma.rMHark.create({
    data: { userId, content, audience: args.audience ?? 'PUBLIC' },
    select: { id: true, content: true, createdAt: true, audience: true },
  });

  if (args.poll) {
    const poll = args.poll;
    await prisma.$transaction(async (tx) => {
      const made = await tx.rMHarkPoll.create({
        data: {
          rmheetId: post.id,
          question: poll.question.trim(),
          multiSelect: !!poll.multiSelect,
          closesAt: poll.durationHours ? new Date(Date.now() + poll.durationHours * 60 * 60 * 1000) : null,
          options: { create: poll.options.map((text, i) => ({ text: text.trim(), position: i })) },
        },
        include: { options: true },
      });
      if (poll.quiz) {
        await tx.rMHarkPoll.update({
          where: { id: made.id },
          data: {
            correctOptionId: quizAnswerOptionId(made.options, poll.correctIndex),
            explanation: normalizeExplanation(poll.explanation),
          },
        });
      }
    });
  }

  if (mediaIds.length > 0) {
    const attached = await resolveMediaForPost({ prisma }, { userId, mediaIds, postId: post.id });
    if (!attached.ok) {
      await prisma.rMHark.delete({ where: { id: post.id } }).catch(() => {});
      return { ok: false, error: attached.error };
    }
    await prisma.rMHark.update({ where: { id: post.id }, data: { imageUrls: attached.urls } });
  }

  void enqueueProgression({
    actorId: userId,
    xp: 25,
    questKey: 'post',
    webhook: { event: 'post.created', data: { postId: post.id } },
  });

  return { ok: true, post };
}

export interface DeletePostResult {
  ok: boolean;
  found: boolean;
  forbidden?: boolean;
}

/** Soft-delete one of the user's own posts. */
export async function deleteOwnPost(userId: string, postId: string): Promise<DeletePostResult> {
  const post = await prisma.rMHark.findUnique({
    where: { id: postId },
    select: { userId: true, deletedAt: true },
  });
  if (!post) return { ok: false, found: false };
  if (post.userId !== userId) return { ok: false, found: true, forbidden: true };
  if (!post.deletedAt) {
    await prisma.rMHark.update({ where: { id: postId }, data: { deletedAt: new Date(), pinnedAt: null } });
    void enqueueProgression({
      actorId: userId,
      webhook: { event: 'post.deleted', data: { postId } },
    });
  }
  return { ok: true, found: true };
}
