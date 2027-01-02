/**
 * The bot worker's database access.
 */
import { deletedReplyText } from '@/lib/moderation/removed-text';
import { db } from '@/lib/db.server';
import { findDmByPair, upsertDm } from '@/lib/chat/chat.server';
import { Db } from '@/lib/db';
import { type DmPrivacy } from '../dm-policy';
import { type BotWorkerSettingsInput } from '../bot-stats';
import { MAX_BOT_COMMENTS_PER_ANNOUNCEMENT } from '../reaction-model';
import { BLOG_COMMENT_MAX_LENGTH } from '@/lib/blog/blog-comments.contract';

// ─── repository ─────────────────────────────────────────────────────────────

export interface BotUserRow {
  id: string;
  botPersona: string;
  botLastPostAt: Date | null;
}

/** What the refresh run reads about a bot's profile. */
export interface BotProfileRow {
  id: string;
  handle: string;
  name: string;
  image: string | null;
  bio: string;
  bannerUrl: string | null;
  botPersona: string;
  createdAt: Date;
}

/** A change to a bot's profile; absent fields are left as they are. */
export interface BotProfilePatch {
  name?: string;
  /** The private persona text (`User.botPersona`), e.g. with a NAME STYLE line added. */
  persona?: string;
  image?: string;
  bio?: string;
  banner?: { url: string; sizeBytes: number };
}

interface SavedSettings extends BotWorkerSettingsInput {
  updatedAt: Date;
}

export interface CommentRow {
  id: string;
  userId: string;
  parentId: string | null;
  rmheetId: string;
  authorIsBot: boolean;
  postUserId: string;
  postDeletedAt: Date | null;
  postUserIsBot: boolean;
  parentUserId: string | null;
  parentUserIsBot: boolean | null;
}

interface ReplyContext {
  postContent: string;
  quotedPostContent: string;
  thread: string[];
}

export interface BotPostRow {
  id: string;
  content: string;
  userId: string;
  quotedContent: string;
}

interface ConversationRow {
  id: string;
  participantOneId: string;
  participantTwoId: string;
  oneIsBot: boolean;
  twoIsBot: boolean;
  /** Sender of the conversation's newest message ('' if none). */
  lastSenderId: string;
}

export interface DmPayload {
  id: string;
  conversationId: string;
  content: string;
  senderId: string;
  read: boolean;
  createdAt: string;
}

/** What a bot reacts to: the live sitewide announcement, or an outside headline. */
export type ReactionKind = 'announcement' | 'news';

/** The live sitewide announcement as the ticks see it. */
export interface LiveAnnouncement {
  /** BlogPost id: the `BotReaction.refKey` of an announcement reaction. */
  id: string;
  title: string;
  description: string;
  slug: string;
  business: string;
  /** Epoch milliseconds. */
  announcedAt: number;
  /** The announcement's body (markdown), for the discussion prompt. */
  content: string;
}

/** A comment in an announcement's discussion (a blog comment; deleted ones excluded). */
export interface DiscussionComment {
  id: string;
  userId: string;
  isBot: boolean;
  /** The author's handle, without the @; '' when they have none. */
  handle: string;
  content: string;
  createdAt: Date;
}

/** Everything the ticks need from the database, so they can be driven without one in tests. */
export interface BotRepo {
  loadSettings(): Promise<SavedSettings | null>;
  countBots(): Promise<number>;
  handleExists(handle: string): Promise<boolean>;
  createBotUser(b: { name: string; handle: string; image: string; persona: string; bio: string }): Promise<string>;
  loadBots(): Promise<BotUserRow[]>;
  /** Every bot's profile, for the refresh run. */
  botProfiles(): Promise<BotProfileRow[]>;
  updateBotProfile(userId: string, patch: BotProfilePatch): Promise<void>;
  insertPost(userId: string, content: string, imageUrls: string[]): Promise<string>;
  touchBot(userId: string): Promise<void>;
  botPersona(botId: string): Promise<string>;
  recentComments(since: Date): Promise<CommentRow[]>;
  commentAlreadyAnswered(commentId: string, targetBotId: string): Promise<boolean>;
  buildReplyContext(commentId: string, maxDepth: number): Promise<ReplyContext | null>;
  insertComment(rmheetId: string, userId: string, content: string, parentId: string | null): Promise<void>;
  recentBotPosts(since: Date): Promise<BotPostRow[]>;
  /** Bots other than `excludeId` ('' = all). */
  botsExcept(excludeId: string): Promise<BotUserRow[]>;
  commentersOnPost(rmheetId: string): Promise<Set<string>>;
  recentBotConversations(since: Date): Promise<ConversationRow[]>;
  /** Newest first. */
  recentDmHistory(conversationId: string): Promise<{ senderId: string; content: string }[]>;
  sendBotDm(conversationId: string, botId: string, content: string): Promise<DmPayload>;
  dmPrivacy(userId: string): Promise<DmPrivacy>;
  followExists(followerId: string, followingId: string): Promise<boolean>;
  conversationOpenerMessages(pOne: string, pTwo: string): Promise<{ senderId: string; createdAt: Date }[] | null>;
  upsertConversation(pOne: string, pTwo: string): Promise<string>;
  recentActiveHumans(since: Date): Promise<string[]>;
  /**
   * Record that a bot reacted to an item. False when this bot already reacted to it (the
   * `(botId, kind, refKey)` unique key), which is "already reacted", not an error.
   */
  recordReaction(r: { botId: string; kind: ReactionKind; refKey: string; postId: string | null }): Promise<boolean>;
  /** How many bots reacted to each of `refKeys` (one query). Keys nobody reacted to are absent. */
  reactionCounts(kind: ReactionKind, refKeys: string[]): Promise<Map<string, number>>;
  /** The reactions these bots already made to these items (one query), for per-bot dedupe. */
  reactionsBy(botIds: string[], refKeys: string[]): Promise<{ botId: string; kind: ReactionKind; refKey: string }[]>;
  /** The newest comments in an announcement's discussion (humans' and bots'), newest first. */
  announcementDiscussion(blogPostId: string): Promise<DiscussionComment[]>;
  /** Add a comment to an announcement's discussion; returns its id. */
  insertDiscussionComment(blogPostId: string, userId: string, content: string): Promise<string>;
  /** A live post's text (and the text of the post it quotes) for a reply prompt; null if gone. */
  postForReply(rmheetId: string): Promise<{ content: string; quotedContent: string } | null>;
}

const REACTION_KINDS: readonly ReactionKind[] = ['announcement', 'news'];
function isReactionKind(v: string): v is ReactionKind {
  return (REACTION_KINDS as readonly string[]).includes(v);
}

/** How many of a discussion's newest comments a bot reads before it joins in. */
const DISCUSSION_CONTEXT_COMMENTS = 60;

const discussionSelect = {
  id: true,
  userId: true,
  content: true,
  createdAt: true,
  user: { select: { isBot: true, handle: true } },
} as const;

export const dbBotRepo: BotRepo = {
  async loadSettings() {
    const row = await db.botWorkerSettings.findUnique({ where: { id: 'default' } });
    if (!row) return null;
    return {
      targetBotCount: row.targetBotCount,
      createBatch: row.createBatch,
      createIntervalMin: row.createIntervalMin,
      postRateMultiplier: row.postRateMultiplier,
      maxPostsPerTick: row.maxPostsPerTick,
      updatedAt: row.updatedAt,
    };
  },
  countBots: () => db.user.count({ where: { isBot: true } }),
  async handleExists(handle) {
    return (await db.user.findUnique({ where: { handle }, select: { id: true } })) != null;
  },
  async createBotUser(b) {
    const row = await db.user.create({
      data: {
        name: b.name,
        handle: b.handle,
        image: b.image,
        isBot: true,
        botPersona: b.persona,
        profile: { create: { bio: b.bio } },
      },
      select: { id: true },
    });
    return row.id;
  },
  async botProfiles() {
    const rows = await db.user.findMany({
      where: { isBot: true },
      select: {
        id: true,
        handle: true,
        name: true,
        image: true,
        botPersona: true,
        createdAt: true,
        profile: { select: { bio: true, bannerUrl: true } },
      },
    });
    return rows.map((r) => ({
      id: r.id,
      handle: r.handle ?? r.id,
      name: r.name ?? '',
      image: r.image,
      bio: r.profile?.bio ?? '',
      bannerUrl: r.profile?.bannerUrl ?? null,
      botPersona: r.botPersona ?? '',
      createdAt: r.createdAt,
    }));
  },
  async updateBotProfile(userId, patch) {
    const user = {
      ...(patch.name !== undefined ? { name: patch.name } : {}),
      ...(patch.image !== undefined ? { image: patch.image } : {}),
      ...(patch.persona !== undefined ? { botPersona: patch.persona } : {}),
    };
    const profile = {
      ...(patch.bio !== undefined ? { bio: patch.bio } : {}),
      ...(patch.banner ? { bannerUrl: patch.banner.url, bannerSizeBytes: patch.banner.sizeBytes } : {}),
    };
    // updateMany / upsert: a bot deleted mid-run is a no-op, not a throw.
    if (Object.keys(user).length > 0) {
      await db.user.updateMany({ where: { id: userId, isBot: true }, data: user });
    }
    if (Object.keys(profile).length > 0) {
      await db.userProfile.upsert({
        where: { userId },
        create: { userId, ...profile },
        update: profile,
      });
    }
    // The feed's cached author display carries the name and avatar.
    const { invalidateUserDisplay } = await import('@/lib/user-display.server');
    invalidateUserDisplay(userId);
  },
  async loadBots() {
    const rows = await db.user.findMany({
      where: { isBot: true },
      select: { id: true, botPersona: true, botLastPostAt: true },
    });
    return rows.map((r) => ({
      id: r.id,
      botPersona: r.botPersona ?? '',
      botLastPostAt: r.botLastPostAt,
    }));
  },
  async insertPost(userId, content, imageUrls) {
    const row = await db.rMHark.create({
      data: { userId, content, imageUrls },
      select: { id: true },
    });
    return row.id;
  },
  async touchBot(userId) {
    await db.user.update({ where: { id: userId }, data: { botLastPostAt: new Date() } });
  },
  async botPersona(botId) {
    const row = await db.user.findFirst({
      where: { id: botId, isBot: true },
      select: { botPersona: true },
    });
    return row?.botPersona ?? '';
  },
  async recentComments(since) {
    const rows = await db.rMHarkComment.findMany({
      where: { createdAt: { gte: since }, deletedAt: null },
      orderBy: { createdAt: 'desc' },
      take: 80,
      select: {
        id: true,
        userId: true,
        parentId: true,
        rmheetId: true,
        user: { select: { isBot: true } },
        rmhark: { select: { userId: true, deletedAt: true, user: { select: { isBot: true } } } },
        parent: { select: { userId: true, user: { select: { isBot: true } } } },
      },
    });
    return rows.map((c) => ({
      id: c.id,
      userId: c.userId,
      parentId: c.parentId,
      rmheetId: c.rmheetId,
      authorIsBot: c.user.isBot,
      postUserId: c.rmhark.userId,
      postDeletedAt: c.rmhark.deletedAt,
      postUserIsBot: c.rmhark.user.isBot,
      parentUserId: c.parent?.userId ?? null,
      parentUserIsBot: c.parent?.user.isBot ?? null,
    }));
  },
  async commentAlreadyAnswered(commentId, targetBotId) {
    const hit = await db.rMHarkComment.findFirst({
      where: { parentId: commentId, userId: targetBotId, deletedAt: null },
      select: { id: true },
    });
    return hit != null;
  },
  async buildReplyContext(commentId, maxDepth) {
    // Walk the ancestor chain (top -> bottom) and resolve the post and any post it quotes.
    // A deleted or moderator-removed reply keeps its text in the row; the bot sees only the
    // placeholder the thread shows, so a public bot reply can never repeat what it said. A
    // deleted target, or a deleted post, gets no reply at all.
    const thread: string[] = [];
    let currentId: string | null = commentId;
    let rmheetId = '';
    for (let depth = 0; currentId && depth < maxDepth + 2; depth++) {
      const node: {
        content: string;
        parentId: string | null;
        rmheetId: string;
        deletedAt: Date | null;
        deletedByAdmin: boolean;
      } | null = await db.rMHarkComment.findUnique({
        where: { id: currentId },
        select: { content: true, parentId: true, rmheetId: true, deletedAt: true, deletedByAdmin: true },
      });
      if (!node) break;
      if (node.deletedAt && depth === 0) return null;
      thread.unshift(node.deletedAt ? deletedReplyText(node.deletedByAdmin) : node.content);
      rmheetId = node.rmheetId;
      currentId = node.parentId;
    }
    if (!rmheetId) return null;
    const post = await db.rMHark.findFirst({
      where: { id: rmheetId, deletedAt: null },
      select: { content: true, original: { select: { content: true, deletedAt: true } } },
    });
    if (!post) return null;
    const quoted = post.original && !post.original.deletedAt ? post.original.content : '';
    return { postContent: post.content, quotedPostContent: quoted, thread };
  },
  async insertComment(rmheetId, userId, content, parentId) {
    await db.$transaction([
      db.rMHarkComment.create({ data: { rmheetId, userId, content, parentId } }),
      db.rMHark.update({ where: { id: rmheetId }, data: { commentCount: { increment: 1 } } }),
    ]);
  },
  async recentBotPosts(since) {
    const rows = await db.rMHark.findMany({
      where: { deletedAt: null, createdAt: { gte: since }, user: { isBot: true } },
      orderBy: { createdAt: 'desc' },
      take: 20,
      select: { id: true, content: true, userId: true, original: { select: { content: true } } },
    });
    return rows.map((p) => ({
      id: p.id,
      content: p.content,
      userId: p.userId,
      quotedContent: p.original?.content ?? '',
    }));
  },
  async botsExcept(excludeId) {
    const rows = await db.user.findMany({
      where: { isBot: true, ...(excludeId ? { id: { not: excludeId } } : {}) },
      select: { id: true, botPersona: true, botLastPostAt: true },
    });
    return rows.map((r) => ({
      id: r.id,
      botPersona: r.botPersona ?? '',
      botLastPostAt: r.botLastPostAt,
    }));
  },
  async commentersOnPost(rmheetId) {
    const rows = await db.rMHarkComment.findMany({
      where: { rmheetId },
      distinct: ['userId'],
      select: { userId: true },
    });
    return new Set(rows.map((r) => r.userId));
  },
  async recentBotConversations(since) {
    // One statement however many conversations (no per-conversation "who spoke last" lookup).
    const rows = await db.$queryRaw<
      {
        id: string;
        participantOneId: string;
        participantTwoId: string;
        one_is_bot: boolean;
        two_is_bot: boolean;
        last_sender_id: string;
      }[]
    >(Db.sql`
      SELECT c.id, m1."userId" AS "participantOneId", m2."userId" AS "participantTwoId",
             p1."isBot" AS one_is_bot, p2."isBot" AS two_is_bot,
             COALESCE(lm."senderId", '') AS last_sender_id
        FROM "chat" c
        JOIN "chat_member" m1 ON m1."chatId" = c.id AND m1."slot" = 1
        JOIN "chat_member" m2 ON m2."chatId" = c.id AND m2."slot" = 2
        JOIN "user" p1 ON p1.id = m1."userId"
        JOIN "user" p2 ON p2.id = m2."userId"
        LEFT JOIN LATERAL (
              SELECT dm."senderId" FROM "chat_message" dm
               WHERE dm."chatId" = c.id
               ORDER BY dm."createdAt" DESC LIMIT 1
             ) lm ON true
       WHERE c."kind" = 'dm' AND c."lastMessageAt" >= ${since}
         AND (p1."isBot" = true OR p2."isBot" = true)
       ORDER BY c."lastMessageAt" DESC
       LIMIT 60`);
    return rows.map((r) => ({
      id: r.id,
      participantOneId: r.participantOneId,
      participantTwoId: r.participantTwoId,
      oneIsBot: r.one_is_bot,
      twoIsBot: r.two_is_bot,
      lastSenderId: r.last_sender_id,
    }));
  },
  async recentDmHistory(conversationId) {
    return db.chatMessage.findMany({
      where: { chatId: conversationId },
      orderBy: { createdAt: 'desc' },
      take: 20,
      select: { senderId: true, content: true },
    });
  },
  async sendBotDm(conversationId, botId, content) {
    const [msg] = await db.$transaction([
      db.chatMessage.create({
        data: { chatId: conversationId, senderId: botId, content },
        select: { id: true, read: true, createdAt: true },
      }),
      db.chat.update({
        where: { id: conversationId },
        data: { lastMessageAt: new Date() },
      }),
    ]);
    return {
      id: msg.id,
      conversationId,
      content,
      senderId: botId,
      read: msg.read,
      createdAt: msg.createdAt.toISOString(),
    };
  },
  async dmPrivacy(userId) {
    const row = await db.userProfile.findUnique({
      where: { userId },
      select: { dmPrivacy: true },
    });
    return (row?.dmPrivacy ?? 'EVERYONE') as DmPrivacy; // no profile row -> default EVERYONE
  },
  async followExists(followerId, followingId) {
    return (
      (await db.follow.findUnique({
        where: { followerId_followingId: { followerId, followingId } },
        select: { id: true },
      })) != null
    );
  },
  async conversationOpenerMessages(pOne, pTwo) {
    const convo = await findDmByPair(pOne, pTwo);
    if (!convo) return null;
    return db.chatMessage.findMany({
      where: { chatId: convo.id },
      orderBy: { createdAt: 'asc' },
      take: 10,
      select: { senderId: true, createdAt: true },
    });
  },
  async upsertConversation(pOne, pTwo) {
    const row = await upsertDm(pOne, pTwo);
    return row.id;
  },
  async recentActiveHumans(since) {
    // Distinct non-bot users who posted or commented in the window (two bounded selects, unioned).
    const [posts, comments] = await Promise.all([
      db.rMHark.findMany({
        where: { createdAt: { gte: since }, deletedAt: null, user: { isBot: false } },
        select: { userId: true },
        take: 200,
      }),
      db.rMHarkComment.findMany({
        where: { createdAt: { gte: since }, deletedAt: null, user: { isBot: false } },
        select: { userId: true },
        take: 200,
      }),
    ]);
    return [...new Set([...posts, ...comments].map((r) => r.userId))];
  },
  async recordReaction(r) {
    try {
      await db.botReaction.create({
        data: { botId: r.botId, kind: r.kind, refKey: r.refKey, postId: r.postId },
        select: { id: true },
      });
      return true;
    } catch (e) {
      if (e instanceof Db.DbError && e.code === 'P2002') return false;
      throw e;
    }
  },
  async reactionCounts(kind, refKeys) {
    const out = new Map<string, number>();
    if (refKeys.length === 0) return out;
    const rows = await db.botReaction.groupBy({
      by: ['refKey'],
      where: { kind, refKey: { in: refKeys } },
      _count: { _all: true },
    });
    for (const row of rows) out.set(row.refKey, row._count._all);
    return out;
  },
  async reactionsBy(botIds, refKeys) {
    if (botIds.length === 0 || refKeys.length === 0) return [];
    const rows = await db.botReaction.findMany({
      where: { botId: { in: botIds }, refKey: { in: refKeys } },
      select: { botId: true, kind: true, refKey: true },
    });
    const out: { botId: string; kind: ReactionKind; refKey: string }[] = [];
    for (const row of rows) {
      if (isReactionKind(row.kind)) out.push({ botId: row.botId, kind: row.kind, refKey: row.refKey });
    }
    return out;
  },
  async announcementDiscussion(blogPostId) {
    const [recent, bots] = await Promise.all([
      db.blogComment.findMany({
        where: { postId: blogPostId, deletedAt: null },
        orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
        take: DISCUSSION_CONTEXT_COMMENTS,
        select: discussionSelect,
      }),
      // Every bot comment (the thread cap, plus slack), so both caps see them all.
      db.blogComment.findMany({
        where: { postId: blogPostId, deletedAt: null, user: { isBot: true } },
        orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
        take: 4 * MAX_BOT_COMMENTS_PER_ANNOUNCEMENT,
        select: discussionSelect,
      }),
    ]);
    const byId = new Map<string, DiscussionComment>();
    for (const r of [...recent, ...bots]) {
      byId.set(r.id, {
        id: r.id,
        userId: r.userId,
        isBot: r.user.isBot,
        handle: r.user.handle ?? '',
        content: r.content,
        createdAt: r.createdAt,
      });
    }
    return [...byId.values()].sort((x, y) => y.createdAt.getTime() - x.createdAt.getTime());
  },
  async insertDiscussionComment(blogPostId, userId, content) {
    const row = await db.blogComment.create({
      data: { postId: blogPostId, userId, content: content.slice(0, BLOG_COMMENT_MAX_LENGTH) },
      select: { id: true },
    });
    return row.id;
  },
  async postForReply(rmheetId) {
    const post = await db.rMHark.findFirst({
      where: { id: rmheetId, deletedAt: null },
      select: { content: true, original: { select: { content: true } } },
    });
    if (!post) return null;
    return { content: post.content, quotedContent: post.original?.content ?? '' };
  },
};
