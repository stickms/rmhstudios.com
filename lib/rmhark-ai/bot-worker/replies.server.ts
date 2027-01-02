/**
 * Bot replies: comments, discussion threads and direct messages.
 */
import { isDeepseekPeak } from '@/lib/ai/deepseek-peak';
import { formatDmHistory } from '../dm-policy';
import { effectiveTickMs, scaledCount } from '../bot-worker-config';
import {
  ANNOUNCEMENT_REACTION_WINDOW_H,
  MAX_BOT_COMMENTS_PER_ANNOUNCEMENT,
  MAX_COMMENTS_PER_BOT_PER_THREAD,
  THREAD_REPLY_PROB,
  ageHours,
  announcementCommentsPerTick,
  pickWeighted,
  samplePoisson,
} from '../reaction-model';
import type { BotPostRow, BotUserRow, CommentRow, DiscussionComment, LiveAnnouncement } from './repo.server';
import { aiPersona, type BotDeps } from './deps.server';
import { currentSettings, isolated, pickOne, shuffled } from './pool.server';

// ─── reply tick ─────────────────────────────────────────────────────────────

/** One in-character reply from `botId` to a comment. Returns whether a reply was created. */
export async function replyToComment(d: BotDeps, botId: string, commentId: string, rmheetId: string): Promise<boolean> {
  const rc = await d.repo.buildReplyContext(commentId, d.cfg.maxReplyDepth);
  if (!rc) return false;
  if (rc.thread.length >= d.cfg.maxReplyDepth) return false;
  const persona = await d.repo.botPersona(botId).catch(() => '');
  const content = await d.ai.reply({
    persona: aiPersona(botId, persona),
    postContent: rc.postContent,
    quotedPostContent: rc.quotedPostContent,
    thread: rc.thread,
  });
  if (content.trim() === '') return false;
  await d.repo.insertComment(rmheetId, botId, content, commentId);
  await d.repo.touchBot(botId).catch((e) => d.log.warn('bot_worker.touch_failed', { bot: botId, err: e?.message }));
  d.log.info('bot_worker.replied', { bot: botId, comment: commentId });
  return true;
}

/** Bots reply to recent comments aimed at them: humans readily, bot-to-bot rarely, depth-capped. */
export async function reactToComments(d: BotDeps): Promise<void> {
  const since = new Date(d.now() - d.cfg.replyLookbackMs);
  const comments = await d.repo.recentComments(since);

  const candidates: { comment: CommentRow; targetId: string; authorIsBot: boolean }[] = [];
  for (const c of comments) {
    // The reply target: the parent comment's author (threaded) or the post's author.
    let targetId: string;
    let targetIsBot: boolean;
    if (c.parentId !== null) {
      targetId = c.parentUserId ?? '';
      targetIsBot = c.parentUserIsBot ?? false;
    } else {
      targetId = c.postUserId;
      targetIsBot = c.postUserIsBot;
    }
    // Only bots reply; the post must exist and not be deleted; never self-reply.
    if (!targetId || !targetIsBot || c.postDeletedAt !== null || targetId === c.userId) continue;
    candidates.push({ comment: c, targetId, authorIsBot: c.authorIsBot });
  }

  // Bot-to-bot replies pause during DeepSeek's peak hours, and never touch a post published from
  // the queue with a pre-written conversation (its bot chatter is the script). Replies to humans
  // are unaffected.
  const peak = isDeepseekPeak(d.now());
  const botCandidatePosts = [...new Set(candidates.filter((c) => c.authorIsBot).map((c) => c.comment.rmheetId))];
  const scripted =
    d.queue && !peak && botCandidatePosts.length > 0
      ? await d.queue.scriptedPostIds(botCandidatePosts).catch(() => new Set<string>())
      : new Set<string>();
  const live = candidates.filter((c) => !c.authorIsBot || (!peak && !scripted.has(c.comment.rmheetId)));

  // Replies scale up with the posting-rate multiplier so a busier feed doesn't leave bots
  // ignoring their threads; they never scale below the configured cap.
  const s = await currentSettings(d);
  const maxReplies = Math.ceil(d.cfg.maxRepliesPerTick * Math.max(1, s.postRateMultiplier));
  let made = 0;
  for (const cand of shuffled(live, d.random)) {
    if (made >= maxReplies) break;
    const prob = cand.authorIsBot ? d.cfg.botToBotProb : d.cfg.reactiveHumanProb;
    if (d.random() > prob) continue;
    await isolated(d, 'bot_worker.reply_failed', async () => {
      // Skip if already answered by this bot.
      if (await d.repo.commentAlreadyAnswered(cand.comment.id, cand.targetId)) return;
      if (await replyToComment(d, cand.targetId, cand.comment.id, cand.comment.rmheetId)) made++;
    });
  }
}

/** One bot that hasn't yet commented leaves a top-level comment on a bot post. */
export async function seedOnPost(d: BotDeps, post: BotPostRow): Promise<void> {
  await isolated(d, 'bot_worker.proactive_failed', async () => {
    const commenters = await d.repo.commentersOnPost(post.id);
    const bots = await d.repo.botsExcept(post.userId);
    const eligible = bots.filter((b) => !commenters.has(b.id));
    if (eligible.length === 0) return;
    const bot = pickOne(eligible, d.random);
    const content = await d.ai.reply({
      persona: aiPersona(bot.id, bot.botPersona),
      postContent: post.content,
      quotedPostContent: post.quotedContent,
      thread: [],
    });
    if (content.trim() === '') return;
    await d.repo.insertComment(post.id, bot.id, content, null); // top-level: no parent
    await d.repo.touchBot(bot.id).catch((e) => d.log.warn('bot_worker.touch_failed', { bot: bot.id, err: e?.message }));
    d.log.info('bot_worker.proactive_reply', { bot: bot.id, post: post.id });
  });
}

/** Bots reply to other bots' recent posts. The expected count scales with the posting-rate multiplier. */
export async function seedBotConversation(d: BotDeps): Promise<void> {
  const s = await currentSettings(d);
  const expected = d.cfg.proactiveProb * s.postRateMultiplier;
  if (expected <= 0) return;
  const recent = await d.repo.recentBotPosts(new Date(d.now() - d.cfg.proactiveLookbackMs));
  if (recent.length === 0) return;
  // Posts published from the queue already carry their pre-written comments: they are left out,
  // and the live count shrinks by their share so total bot comments per post stay where they were.
  const scripted = d.queue
    ? await d.queue.scriptedPostIds(recent.map((p) => p.id)).catch(() => new Set<string>())
    : new Set<string>();
  const posts = recent.filter((p) => !scripted.has(p.id));
  if (posts.length === 0) return;
  const n = scaledCount(expected * (posts.length / recent.length), d.random());
  for (let i = 0; i < n; i++) await seedOnPost(d, pickOne(posts, d.random));
}

/** How strongly a thread reply favours recent comments: the n-th newest weighs this to the n. */
const THREAD_RECENCY_DECAY = 0.7;

/** How many earlier comments a reply in the discussion sees, oldest first, ending at the one it answers. */
const DISCUSSION_REPLY_CONTEXT = 6;

/** What a discussion prompt reads as "the post": the announcement itself. */
function announcementPostText(a: LiveAnnouncement): string {
  const body = a.content.trim().slice(0, 1500);
  return [a.title, a.description, body].filter((x) => x.trim() !== '').join('\n\n');
}

/**
 * `bot` answers one of `others` (newest first; recent ones favoured, humans' and bots' alike),
 * never its own. The discussion is flat, so the answer opens with the author's @handle and its
 * prompt sees the comments that led up to the one it answers. Null when nothing was written.
 */
async function answerDiscussionComment(
  d: BotDeps,
  bot: BotUserRow,
  a: LiveAnnouncement,
  thread: readonly DiscussionComment[],
  others: readonly DiscussionComment[],
): Promise<DiscussionComment | null> {
  const target = pickWeighted(
    others,
    others.map((_, rank) => Math.pow(THREAD_RECENCY_DECAY, rank)),
    d.random(),
  );
  if (!target || target.userId === bot.id) return null;
  // `thread` is newest first: take the target and the few before it, then read them oldest first.
  const at = thread.findIndex((c) => c.id === target.id);
  const context = thread
    .slice(at, at + DISCUSSION_REPLY_CONTEXT)
    .reverse()
    .map((c) => c.content);
  const text = (
    await d.ai.reply({
      persona: aiPersona(bot.id, bot.botPersona),
      postContent: announcementPostText(a),
      quotedPostContent: '',
      thread: context,
    })
  ).trim();
  if (text === '') return null;
  const mention = target.handle ? `@${target.handle}` : '';
  const content = mention && !text.includes(mention) ? `${mention} ${text}` : text;
  return writeDiscussionComment(d, bot, a, content);
}

/** A comment from `bot` on the announcement itself. Null when nothing was written. */
async function commentOnAnnouncement(
  d: BotDeps,
  bot: BotUserRow,
  a: LiveAnnouncement,
): Promise<DiscussionComment | null> {
  const text = (
    await d.ai.reply({
      persona: aiPersona(bot.id, bot.botPersona),
      postContent: announcementPostText(a),
      quotedPostContent: '',
      thread: [],
    })
  ).trim();
  if (text === '') return null;
  return writeDiscussionComment(d, bot, a, text);
}

async function writeDiscussionComment(
  d: BotDeps,
  bot: BotUserRow,
  a: LiveAnnouncement,
  content: string,
): Promise<DiscussionComment> {
  const id = await d.repo.insertDiscussionComment(a.id, bot.id, content);
  await d.repo.touchBot(bot.id).catch((e) => d.log.warn('bot_worker.touch_failed', { bot: bot.id, err: e?.message }));
  return { id, userId: bot.id, isBot: true, handle: '', content, createdAt: new Date(d.now()) };
}

/**
 * Bots talk in the live announcement's discussion: the blog comments under its post. Each tick
 * draws how many new bot comments land there from a Poisson whose rate follows
 * `announcementCommentsPerTick` (a burst that fades into a trickle until the reaction window
 * closes), scaled by the admin posting-rate multiplier like the other proactive chatter. Each new
 * comment, from a bot below its per-thread cap, either answers someone else's comment, a human's
 * or a bot's (THREAD_REPLY_PROB, favouring recent ones, never its own), with the comments before
 * it as context, or comments on the announcement itself. Stops at the thread cap, which counts
 * bot comments only.
 */
export async function seedAnnouncementThread(d: BotDeps): Promise<number> {
  if (!d.cfg.reactionsEnabled || !d.announcement) return 0;
  const s = await currentSettings(d);
  if (s.postRateMultiplier <= 0) return 0; // paused from /admin/bots
  const a = await d.announcement().catch(() => null);
  if (!a) return 0;
  const ageH = ageHours(d.now(), a.announcedAt);
  if (ageH > ANNOUNCEMENT_REACTION_WINDOW_H) return 0;
  const lambda = announcementCommentsPerTick(ageH, effectiveTickMs(d.cfg.replyTickMs)) * s.postRateMultiplier;
  const n = samplePoisson(lambda, d.random);
  if (n === 0) return 0;

  // Newest first, so a lower index is a more recent comment.
  const thread = [...(await d.repo.announcementDiscussion(a.id))].sort(
    (x, y) => y.createdAt.getTime() - x.createdAt.getTime(),
  );
  const perBot = new Map<string, number>();
  let total = 0;
  for (const c of thread) {
    if (!c.isBot) continue;
    perBot.set(c.userId, (perBot.get(c.userId) ?? 0) + 1);
    total++;
  }
  if (total >= MAX_BOT_COMMENTS_PER_ANNOUNCEMENT) return 0;
  const bots = (await d.repo.botsExcept('')).filter((b) => b.botPersona !== '');
  let made = 0;

  for (let i = 0; i < n && total < MAX_BOT_COMMENTS_PER_ANNOUNCEMENT; i++) {
    const eligible = bots.filter((b) => (perBot.get(b.id) ?? 0) < MAX_COMMENTS_PER_BOT_PER_THREAD);
    if (eligible.length === 0) break;
    const bot = pickOne(eligible, d.random);
    const others = thread.filter((c) => c.userId !== bot.id);
    const threaded = others.length > 0 && d.random() < THREAD_REPLY_PROB;
    let written: DiscussionComment | null;
    try {
      written = threaded
        ? await answerDiscussionComment(d, bot, a, thread, others)
        : await commentOnAnnouncement(d, bot, a);
    } catch (e) {
      d.log.error('bot_worker.announcement_comment_failed', { bot: bot.id, err: (e as Error)?.message });
      written = null;
    }
    if (!written) continue;
    thread.unshift(written);
    made++;
    total++;
    perBot.set(bot.id, (perBot.get(bot.id) ?? 0) + 1);
    d.log.info('bot_worker.announcement_comment', { bot: bot.id, post: a.id, threaded });
  }
  return made;
}

/** Queued comments released per reply tick. */
const RELEASE_BATCH = 50;

/**
 * Publish the pre-written comments that are due. A comment whose post is gone (deleted) is
 * discarded with everything under it; so is a reply under a comment a human has answered, since
 * it was written without seeing the human (who gets a live reply instead). Releasing makes no
 * model call, so it runs at all hours, but not while posting is paused from /admin/bots.
 */
export async function releaseQueuedComments(d: BotDeps): Promise<number> {
  const q = d.queue;
  if (!q) return 0;
  const s = await currentSettings(d);
  if (s.postRateMultiplier <= 0) return 0;
  const at = new Date(d.now());
  const due = await q.dueComments(at, RELEASE_BATCH);
  let made = 0;
  for (const c of due) {
    try {
      const post = await d.repo.postForReply(c.postId);
      const humanJoined = c.isReply && (c.parentCommentId === null || (await q.humanRepliedTo(c.parentCommentId)));
      if (!post || humanJoined) {
        await q.discardSubtree(c.id, at);
        continue;
      }
      await q.publishComment(c, at);
      made++;
    } catch (e) {
      d.log.error('bot_worker.queue_release_failed', { comment: String(c.id), err: (e as Error)?.message });
    }
  }
  if (made > 0) d.log.info('bot_worker.queue_released', { comments: made });
  return made;
}

export async function runReplyTick(d: BotDeps): Promise<void> {
  await isolated(d, 'bot_worker.queue_release_failed', async () => {
    await releaseQueuedComments(d);
  });
  await isolated(d, 'bot_worker.react_failed', () => reactToComments(d));
  // Live bot-to-bot chatter is never urgent: it pauses during DeepSeek's peak hours.
  if (!isDeepseekPeak(d.now())) await isolated(d, 'bot_worker.seed_failed', () => seedBotConversation(d));
  await isolated(d, 'bot_worker.announcement_thread_failed', async () => {
    await seedAnnouncementThread(d);
  });
}

// ─── DM tick ────────────────────────────────────────────────────────────────

const MAX_DM_BURST = 3;

/** Bots reply when a human spoke last in a 1:1 conversation with exactly one bot participant. */
export async function answerDirectMessages(d: BotDeps): Promise<void> {
  const convos = await d.repo.recentBotConversations(new Date(d.now() - d.cfg.dmLookbackMs));

  const candidates: { conversationId: string; botId: string; humanId: string }[] = [];
  for (const c of convos) {
    if (c.oneIsBot === c.twoIsBot) continue; // both bots or neither: skip
    const [botId, humanId] = c.oneIsBot
      ? [c.participantOneId, c.participantTwoId]
      : [c.participantTwoId, c.participantOneId];
    // lastSenderId rides along on the conversations query, so there is no per-conversation lookup.
    if (c.lastSenderId === '' || c.lastSenderId === botId) continue; // nothing new from the human
    candidates.push({ conversationId: c.id, botId, humanId });
  }

  let made = 0;
  for (const c of shuffled(candidates, d.random)) {
    if (made >= d.cfg.maxDmRepliesPerTick) break;
    if (d.random() > d.cfg.reactiveDmProb) continue;
    await isolated(d, 'bot_worker.dm_reply_failed', async () => {
      const persona = await d.repo.botPersona(c.botId).catch(() => '');
      if (persona === '') return;
      // History is newest-first; reverse to oldest-first for the prompt.
      const history = (await d.repo.recentDmHistory(c.conversationId)).reverse();
      const turns = formatDmHistory(history, c.botId);
      // A reply is a short burst of 1-3 messages, like a person texting. Bots only ever answer
      // a human who wrote first; they never open a conversation (no unsolicited DMs).
      const burst = 1 + Math.floor(d.random() * MAX_DM_BURST);
      const typing = { conversationId: c.conversationId, senderId: c.botId, isTyping: true };
      let turnsSoFar = turns;
      for (let i = 0; i < Math.min(burst, MAX_DM_BURST); i++) {
        await d.notify.typing(c.humanId, typing);
        let content: string;
        try {
          content = await d.ai.dmReply(aiPersona(c.botId, persona), turnsSoFar);
        } finally {
          await d.notify.typing(c.humanId, { ...typing, isTyping: false });
        }
        if (content.trim() === '') break;
        const msg = await d.repo.sendBotDm(c.conversationId, c.botId, content);
        await d.notify.messageDelivered(c.humanId, msg);
        turnsSoFar = [...turnsSoFar, { from: 'you', text: content }];
      }
      made++;
      d.log.info('bot_worker.dm_answered', { bot: c.botId, human: c.humanId });
    });
  }
}

export async function runDmTick(d: BotDeps): Promise<void> {
  await isolated(d, 'bot_worker.dm_answer_failed', () => answerDirectMessages(d));
}
