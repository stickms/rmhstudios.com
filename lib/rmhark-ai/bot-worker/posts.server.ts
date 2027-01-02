/**
 * Bot posts: the post tick, reactions to news, and the off-peak queue.
 */
import { isDeepseekPeak } from '@/lib/ai/deepseek-peak';
import { type BotQueueRepo, type QueuedCommentInput } from '../bot-queue.server';
import { FILL_CAP, QUEUE_TTL_MS, bufferTarget, commentDelayMs, commentMean, replyDelayMs } from '../bot-queue-plan';
import { habitPostsPerDay } from '../bot-stats';
import { effectiveTickMs, scaledCount, shouldPost } from '../bot-worker-config';
import { cleanGeneratedText } from '../persona';
import {
  MAX_REACTION_LINK_LENGTH,
  REACTION_LINK_PROB,
  ageHours,
  headlineWeight,
  pickWeighted,
  postKindPmf,
  sampleKind,
  type Headline,
  type PostKind,
  type PostKindPmf,
} from '../reaction-model';
import { getBusiness } from '@/lib/businesses';
import { MAX_RMHARK_LENGTH } from '@/lib/rmhark-limits';
import { SITE_URL } from '@/lib/seo';
import type { BotUserRow, LiveAnnouncement, ReactionKind } from './repo.server';
import { aiPersona, type BotDeps } from './deps.server';
import { currentSettings, forEachLimited, shuffled } from './pool.server';

// ─── post tick ──────────────────────────────────────────────────────────────

/**
 * What a post tick knows about the items bots can react to. Loaded ONCE per tick (not per bot)
 * by `loadReactionContext` and shared by the tick's bots, which update it as they go so two bots
 * in one tick spread across headlines instead of piling onto one.
 */
export interface ReactionContext {
  now: number;
  announcement: LiveAnnouncement | null;
  /** Hours since the announcement went live; null when none is live. */
  announcementAgeH: number | null;
  /** Headlines still young enough to react to. */
  headlines: Headline[];
  /** Bots that reacted to each headline so far, including earlier in this tick. */
  headlineReactions: Map<string, number>;
  /** `reactionKey(...)` of every reaction the tick's bots have made (before and during the tick). */
  reacted: Set<string>;
}

export function reactionKey(botId: string, kind: ReactionKind, refKey: string): string {
  return `${botId}\n${kind}\n${refKey}`;
}

/**
 * Load the live announcement, the fresh headlines, the per-headline reaction counts and what the
 * due bots already reacted to. Null (every bot posts as usual) when reactions are switched off,
 * nobody is due, or the reaction tables cannot be read (without them a bot could react twice).
 * Never throws.
 */
export async function loadReactionContext(d: BotDeps, botIds: string[]): Promise<ReactionContext | null> {
  if (!d.cfg.reactionsEnabled || botIds.length === 0) return null;
  try {
    const now = d.now();
    const [announcement, allHeadlines] = await Promise.all([
      (d.announcement?.() ?? Promise.resolve(null)).catch(() => null),
      (d.headlines?.() ?? Promise.resolve([])).catch((): Headline[] => []),
    ]);
    const headlines = allHeadlines.filter((h) => headlineWeight(ageHours(now, h.publishedAt), 0) > 0);
    const refKeys = headlines.map((h) => h.key);
    if (announcement) refKeys.push(announcement.id);
    const ctx: ReactionContext = {
      now,
      announcement,
      announcementAgeH: announcement ? ageHours(now, announcement.announcedAt) : null,
      headlines,
      headlineReactions: new Map(),
      reacted: new Set(),
    };
    if (refKeys.length === 0) return ctx;
    const [counts, mine] = await Promise.all([
      headlines.length > 0
        ? d.repo.reactionCounts(
            'news',
            headlines.map((h) => h.key),
          )
        : Promise.resolve(new Map<string, number>()),
      d.repo.reactionsBy(botIds, refKeys),
    ]);
    ctx.headlineReactions = counts;
    for (const r of mine) ctx.reacted.add(reactionKey(r.botId, r.kind, r.refKey));
    return ctx;
  } catch (e) {
    d.log.warn('bot_worker.reaction_context_failed', { err: (e as Error)?.message });
    return null;
  }
}

/** The headlines this bot has not reacted to yet. */
function openHeadlines(ctx: ReactionContext, botId: string): Headline[] {
  return ctx.headlines.filter((h) => !ctx.reacted.has(reactionKey(botId, 'news', h.key)));
}

/**
 * What this bot may post about: `postKindPmf`, with the kinds it cannot use (an announcement it
 * already reacted to, no headline left that it has not covered) removed and the rest re-normalised,
 * so a bot that already reacted falls through to news or its usual post and never loses its turn.
 */
export function reactionPmf(ctx: ReactionContext, botId: string): PostKindPmf {
  const base = postKindPmf({
    announcementAgeH: ctx.announcementAgeH,
    headlineCount: ctx.headlines.length,
  });
  const a = ctx.announcement;
  const announcement = a && !ctx.reacted.has(reactionKey(botId, 'announcement', a.id)) ? base.announcement : 0;
  const news = openHeadlines(ctx, botId).length > 0 ? base.news : 0;
  const total = announcement + news + base.usual;
  if (total <= 0) return { announcement: 0, news: 0, usual: 1 };
  return { announcement: announcement / total, news: news / total, usual: base.usual / total };
}

/** A headline for this bot: fresh ones that few bots covered win (`headlineWeight`). */
export function pickHeadline(ctx: ReactionContext, botId: string, u: number): Headline | null {
  const open = openHeadlines(ctx, botId);
  const weights = open.map((h) =>
    headlineWeight(ageHours(ctx.now, h.publishedAt), ctx.headlineReactions.get(h.key) ?? 0),
  );
  return pickWeighted(open, weights, u);
}

/** Smallest room left for the post's own words before a link is dropped instead of squeezing them. */
const MIN_TEXT_BESIDE_LINK = 40;

/**
 * The post with the link on its own line, the way the announcement's own feed post carries its
 * link (a bare absolute http(s) URL is what the feed renders as a link). A link that is not
 * http(s), or longer than `MAX_REACTION_LINK_LENGTH`, is left off.
 *
 * The text is always kept within the RMHark limit (clipped on a word boundary if it is not).
 * `linkOutsideLimit` decides whether the link counts against that limit:
 *  - false (announcements): the whole post, link included, fits in the limit, so the text is
 *    clipped to make room, and a link that would leave the text under `MIN_TEXT_BESIDE_LINK`
 *    characters is dropped instead of squeezing the words.
 *  - true (news): the text keeps the whole limit and the link is added after it, so the post's
 *    content may exceed the limit by `\n` plus the link. Outside links are long (Google News
 *    article links run 170-550 characters), and the post must carry one to show it is real news.
 *    Nothing reads a post's length back: the column is `Text`, the limit is enforced on write
 *    by the user-facing schemas only, and bots insert through the repo directly.
 */
export function withReactionLink(
  text: string,
  link: string,
  include: boolean,
  { linkOutsideLimit = false }: { linkOutsideLimit?: boolean } = {},
): string {
  if (!include || link.length > MAX_REACTION_LINK_LENGTH || !/^https?:\/\/\S+$/i.test(link)) {
    return text;
  }
  const room = linkOutsideLimit ? MAX_RMHARK_LENGTH : MAX_RMHARK_LENGTH - link.length - 1;
  if (room < MIN_TEXT_BESIDE_LINK) return text;
  const body = text.length <= room ? text : cleanGeneratedText(text, room);
  return `${body}\n${link}`;
}

/**
 * Write one reaction post. False when there turned out to be nothing to react to, so the caller
 * posts as usual; true once a reaction was attempted (posted, or an empty generation dropped).
 */
async function postReaction(d: BotDeps, b: BotUserRow, ctx: ReactionContext, kind: ReactionKind): Promise<boolean> {
  let item: { refKey: string; title: string; summary: string; source: string; link: string };
  if (kind === 'announcement') {
    const a = ctx.announcement;
    if (!a) return false;
    item = {
      refKey: a.id,
      title: a.title,
      summary: a.description,
      source: getBusiness(a.business).name,
      link: `${SITE_URL}/blog/${a.slug}`,
    };
  } else {
    const h = pickHeadline(ctx, b.id, d.random());
    if (!h) return false;
    item = { refKey: h.key, title: h.title, summary: h.summary, source: h.source, link: h.url };
  }

  // Claim it in the shared context before the first await, so the tick's other bots see it.
  const key = reactionKey(b.id, kind, item.refKey);
  const bump = (by: number) => {
    if (kind === 'news') {
      ctx.headlineReactions.set(item.refKey, (ctx.headlineReactions.get(item.refKey) ?? 0) + by);
    }
  };
  ctx.reacted.add(key);
  bump(1);
  let posted = false;
  try {
    const text = await d.ai.reactionPost({
      persona: aiPersona(b.id, b.botPersona),
      kind,
      title: item.title,
      summary: item.summary,
      source: item.source,
    });
    if (text.trim() === '') return true;
    // Post the article itself, not the feed's redirect, so the post unfurls as the article.
    if (kind === 'news' && d.resolveLink) {
      item.link = await d.resolveLink(item.link).catch(() => item.link);
    }
    // A headline reaction always carries its link (and the link is outside the text limit); an
    // announcement's link is a coin flip and must fit within the limit. `||` skips the draw for news.
    const content = withReactionLink(text, item.link, kind === 'news' || d.random() < REACTION_LINK_PROB, {
      linkOutsideLimit: kind === 'news',
    });
    const postId = await d.repo.insertPost(b.id, content, []);
    posted = true;
    const recorded = await d.repo.recordReaction({ botId: b.id, kind, refKey: item.refKey, postId }).catch((e) => {
      d.log.warn('bot_worker.reaction_record_failed', { bot: b.id, err: e?.message });
      return true;
    });
    if (!recorded) d.log.warn('bot_worker.reaction_duplicate', { bot: b.id, kind, refKey: item.refKey });
    await d.repo.touchBot(b.id).catch((e) => d.log.warn('bot_worker.touch_failed', { bot: b.id, err: e?.message }));
    d.log.info('bot_worker.reaction_posted', {
      bot: b.id,
      kind,
      refKey: item.refKey,
      linked: content !== text,
    });
    return true;
  } finally {
    if (!posted) {
      ctx.reacted.delete(key);
      bump(-1);
    }
  }
}

// ─── off-peak queue ─────────────────────────────────────────────────────────

/** One fill run's shared state: model calls left, the bots who may comment, the comment mean. */
interface FillBudget {
  left: number;
  /** Bots with a persona, the pool commenters are drawn from. */
  bots: BotUserRow[];
  /** Mean pre-written top-level comments per queued post (`commentMean`). */
  commentMean: number;
}

/** Draw `n` distinct items (fewer if there are not enough). */
function pickDistinct<T>(items: readonly T[], n: number, random: () => number): T[] {
  return shuffled(items, random).slice(0, Math.max(0, n));
}

/**
 * The reply chain under one pre-written comment: while `botToBotProb` lands and the thread is
 * under `maxReplyDepth`, the other party answers (author, then commenter, then author...), each
 * reply written with the thread so far as context, as `replyToComment` writes a live one.
 * A failed or empty generation ends the chain there.
 */
async function writeChain(
  d: BotDeps,
  content: string,
  speakers: readonly [BotUserRow, BotUserRow],
  thread: string[],
  budget: FillBudget,
): Promise<QueuedCommentInput[]> {
  if (budget.left <= 0 || thread.length >= d.cfg.maxReplyDepth) return [];
  if (d.random() >= d.cfg.botToBotProb) return [];
  const speaker = speakers[(thread.length - 1) % 2 === 0 ? 0 : 1];
  budget.left--;
  const text = await d.ai
    .reply({
      persona: aiPersona(speaker.id, speaker.botPersona),
      postContent: content,
      quotedPostContent: '',
      thread,
    })
    .catch(() => '');
  if (text.trim() === '') return [];
  const replies = await writeChain(d, content, speakers, [...thread, text], budget);
  return [{ botId: speaker.id, content: text, delayMs: replyDelayMs(d.random()), replies }];
}

/**
 * The bot conversation pre-written with a queued post: `scaledCount(commentMean)` top-level
 * comments from distinct bots other than the author (written as `seedOnPost` writes a live one),
 * each followed by its reply chain. A failed generation drops only that comment's subtree.
 */
async function writeConversation(
  d: BotDeps,
  author: BotUserRow,
  content: string,
  budget: FillBudget,
): Promise<QueuedCommentInput[]> {
  const n = scaledCount(budget.commentMean, d.random());
  if (n === 0) return [];
  const commenters = pickDistinct(
    budget.bots.filter((b) => b.id !== author.id),
    n,
    d.random,
  );
  const out: QueuedCommentInput[] = [];
  for (const c of commenters) {
    if (budget.left <= 0) break;
    budget.left--;
    const text = await d.ai
      .reply({
        persona: aiPersona(c.id, c.botPersona),
        postContent: content,
        quotedPostContent: '',
        thread: [],
      })
      .catch(() => '');
    if (text.trim() === '') continue;
    // In the chain the author answers first (speakers[0]), then the commenter.
    const replies = await writeChain(d, content, [author, c], [text], budget);
    out.push({ botId: c.id, content: text, delayMs: commentDelayMs(d.random()), replies });
  }
  return out;
}

/** Write one usual post (and its conversation) for `b` into the queue. */
async function queueOnePost(d: BotDeps, q: BotQueueRepo, b: BotUserRow, budget: FillBudget): Promise<boolean> {
  budget.left--;
  const content = await d.ai.post(aiPersona(b.id, b.botPersona));
  if (content.trim().length === 0) return false;
  // The picture draw happens now, as it would at live posting time; only the DeepSeek half (the
  // visual prompt) is written ahead. The paid image is made at publish, inside the daily image cap.
  let imagePrompt: string | null = null;
  if (d.ai.imagePrompt && d.ai.imageConfigured() && d.random() < d.cfg.imageProb && budget.left > 0) {
    budget.left--;
    imagePrompt = (await d.ai.imagePrompt(content).catch(() => '')).trim() || null;
  }
  const comments = await writeConversation(d, b, content, budget);
  await q.enqueue({
    botId: b.id,
    content,
    imagePrompt,
    expiresAt: new Date(d.now() + QUEUE_TTL_MS),
    comments,
  });
  return true;
}

/**
 * The off-peak fill run: tops each bot's queue of usual posts up to `bufferTarget` (enough for
 * the longest stretch without a fill run), round-robin across bots so a capped run is shared,
 * at most `FILL_CAP` model calls. Does nothing during DeepSeek's peak hours, while posting is
 * paused from /admin/bots, or without a queue. Returns the posts queued.
 */
export async function runFillTick(d: BotDeps): Promise<number> {
  const q = d.queue;
  if (!q) return 0;
  const now = d.now();
  if (isDeepseekPeak(now)) return 0;
  const s = await currentSettings(d);
  if (s.postRateMultiplier <= 0) return 0;
  await q.deleteExpired(new Date(now));
  const bots = (await d.repo.loadBots()).filter((b) => b.botPersona !== '');
  const pending = await q.pendingCounts(new Date(now));
  const wants = new Map<string, number>();
  for (const b of bots) {
    const want = bufferTarget(habitPostsPerDay(b.botPersona) * s.postRateMultiplier) - (pending.get(b.id) ?? 0);
    if (want > 0) wants.set(b.id, want);
  }
  const botPostsPerHour = bots.reduce((sum, b) => sum + habitPostsPerDay(b.botPersona) * s.postRateMultiplier, 0) / 24;
  const budget: FillBudget = {
    left: FILL_CAP,
    bots,
    commentMean: commentMean(
      d.cfg.proactiveProb,
      s.postRateMultiplier,
      effectiveTickMs(d.cfg.replyTickMs),
      botPostsPerHour,
    ),
  };
  let queued = 0;
  let order = shuffled(
    bots.filter((b) => wants.has(b.id)),
    d.random,
  );
  while (order.length > 0 && budget.left > 0) {
    const next: BotUserRow[] = [];
    for (const b of order) {
      if (budget.left <= 0) break;
      try {
        if (await queueOnePost(d, q, b, budget)) queued++;
      } catch (e) {
        d.log.error('bot_worker.queue_failed', { bot: b.id, err: (e as Error)?.message });
      }
      const left = (wants.get(b.id) ?? 0) - 1;
      wants.set(b.id, left);
      if (left > 0) next.push(b);
    }
    order = next;
  }
  if (queued > 0) d.log.info('bot_worker.queue_filled', { queued, calls: FILL_CAP - budget.left });
  return queued;
}

/**
 * Publish the bot's oldest queued usual post, if it has one. A publish that fails hands the row
 * back (`unclaim`) and rethrows, so the post is not lost. Returns whether a queued post went out.
 */
async function postFromQueue(d: BotDeps, b: BotUserRow): Promise<boolean> {
  const q = d.queue;
  if (!q) return false;
  const at = new Date(d.now());
  const claimed = await q.claimNext(b.id, at).catch((e) => {
    d.log.warn('bot_worker.queue_claim_failed', { bot: b.id, err: (e as Error)?.message });
    return null;
  });
  if (!claimed) return false;
  let postId: string;
  try {
    let imageUrls: string[] = [];
    if (claimed.imagePrompt && d.ai.imageConfigured()) {
      const url = await d.ai.image(claimed.content, b.id, claimed.imagePrompt).catch(() => null);
      if (url) imageUrls = [url];
    }
    postId = await d.repo.insertPost(b.id, claimed.content, imageUrls);
  } catch (e) {
    await q.unclaim(claimed.id).catch(() => undefined);
    throw e;
  }
  await q
    .markPublished(claimed.id, postId, at)
    .catch((e) => d.log.warn('bot_worker.queue_mark_failed', { bot: b.id, err: (e as Error)?.message }));
  await d.repo.touchBot(b.id).catch((e) => d.log.warn('bot_worker.touch_failed', { bot: b.id, err: e?.message }));
  d.log.info('bot_worker.posted', {
    bot: b.id,
    queued: true,
    preview: [...claimed.content].slice(0, 60).join(''),
  });
  return true;
}

/**
 * Generate and insert one post for a bot. With a reaction context, what it writes about is drawn
 * from `reactionPmf`: the live announcement, a headline, or its usual post. Failure-isolated: one
 * bad generation never takes down the tick.
 */
export async function postAsBot(d: BotDeps, b: BotUserRow, ctx: ReactionContext | null = null): Promise<void> {
  try {
    const kind: PostKind = ctx ? sampleKind(reactionPmf(ctx, b.id), d.random()) : 'usual';
    if (kind !== 'usual' && ctx && (await postReaction(d, b, ctx, kind))) return;
    // A usual post comes from the off-peak queue when the bot has one written; live otherwise.
    if (await postFromQueue(d, b)) return;
    const content = await d.ai.post(aiPersona(b.id, b.botPersona));
    if (content.trim().length === 0) return;
    // Occasionally attach an AI image. A failed image never blocks the post: it goes out text-only.
    let imageUrls: string[] = [];
    if (d.ai.imageConfigured() && d.random() < d.cfg.imageProb) {
      const url = await d.ai.image(content, b.id).catch(() => null);
      if (url) imageUrls = [url];
    }
    await d.repo.insertPost(b.id, content, imageUrls);
    await d.repo.touchBot(b.id).catch((e) => d.log.warn('bot_worker.touch_failed', { bot: b.id, err: e?.message }));
    d.log.info('bot_worker.posted', { bot: b.id, preview: [...content].slice(0, 60).join('') });
  } catch (e) {
    d.log.error('bot_worker.post_failed', { bot: b.id, err: (e as Error)?.message });
  }
}

/**
 * Load all bots, keep those due this tick, shuffle, cap, and post GenConcurrency at a time. The
 * reaction context (announcement, headlines, reaction counts) is loaded once for the whole tick.
 */
export async function runPostTick(d: BotDeps): Promise<number> {
  const s = await currentSettings(d);
  if (s.postRateMultiplier <= 0) return 0; // posting paused from /admin/bots
  const bots = await d.repo.loadBots();
  if (bots.length === 0) return 0;
  const now = d.now();
  const tickMs = effectiveTickMs(d.cfg.postTickMs);
  const due = shuffled(
    bots.filter((b) => shouldPost(b, s.postRateMultiplier, tickMs, now, d.random())),
    d.random,
  ).slice(0, s.maxPostsPerTick);
  const ctx = await loadReactionContext(
    d,
    due.map((b) => b.id),
  );
  await forEachLimited(due.length, d.cfg.genConcurrency, (i) => postAsBot(d, due[i]!, ctx));
  return due.length;
}
