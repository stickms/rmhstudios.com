/**
 * The RMHark bot-worker (D3: ported from the Go worker `internal/botworker`, which
 * ported the original Node worker). Server-only; runs in the `jobs` worker as
 * pg-boss crons. It keeps a pool of AI-generated synthetic users and posts,
 * replies and DMs from them in their own voice. Bots never reveal they are bots.
 *
 *   bot-worker.maintain   every minute: top the pool up when the admin interval has elapsed
 *                          (or an admin just saved settings), and once at boot.
 *   bot-worker.post       BOT_POST_TICK_MS (default 5 min): due bots post, capped per tick. A due
 *                          bot may react to the live sitewide announcement or an outside headline
 *                          instead of its usual post (`./reaction-model`, BOT_REACTIONS_ENABLED). A
 *                          headline reaction always ends with the article link (outside the 280-char
 *                          text limit); an announcement reaction links half the time, within it.
 *   bot-worker.reply      BOT_REPLY_TICK_MS (default = post tick): answer comments aimed at
 *                          bots, then proactive bot-to-bot comments, then comments in the
 *                          live announcement's discussion (the blog comments under its post).
 *   bot-worker.dm         BOT_DM_TICK_MS (default 1 min): answer humans' DMs, rarely open one.
 *   bot-worker.refresh    hourly, and once at boot: first give every bot still on its old placeholder
 *                          avatar a first update; once none is left, let a bot's avatar, banner, bio and
 *                          display name drift now and then (`./bot-look`, BOT_PROFILE_REFRESH). The
 *                          pictures are public-domain photos found online (`./stock-image.server`).
 *
 * Idles (registers nothing) without DEEPSEEK_API_KEY. Every tick is failure-isolated:
 * one bad generation or row is logged and skipped, a tick never throws, so pg-boss
 * never retries (and so never double-posts). A queue uses the `exclusive` policy, which
 * is the old per-tick reentrancy guard: a tick that is still running is not stacked.
 *
 * Reused rather than re-implemented: persona tables (`./persona`), the prompts and
 * DeepSeek calls (`./generate.server`, model from DEEPSEEK_FLASH), post
 * images (`./image.server`: xAI, shared daily budget, S3), DM policy (`./dm-policy`),
 * the per-bot posting rate (`./bot-stats`) and the handle rules (`@/lib/handle`).
 *
 * Differences from the Go worker (deliberate): prompts and output cleaning are the
 * `generate.server` ones the Go copy was ported from (it drifted); pg-boss cron is
 * one-minute granular; BOT_AI_BASE_URL (a test stand-in hook) is gone; JobRuns
 * counters are structured log lines (`bot_worker.*`) instead of Prometheus.
 */
import { isRmharkAIConfigured } from './generate.server';
import { cronForInterval, BOT_REFRESH_CRON } from './bot-worker-config';
import { consoleLog, defaultDeps, type BotDeps } from './bot-worker/deps.server';
import { isolated, runMaintainTick, runRefreshTick } from './bot-worker/pool.server';
import { runFillTick, runPostTick } from './bot-worker/posts.server';
import { runDmTick, runReplyTick } from './bot-worker/replies.server';
export {
  dbBotRepo,
  type BotUserRow,
  type BotProfileRow,
  type CommentRow,
  type LiveAnnouncement,
  type DiscussionComment,
  type BotRepo,
} from './bot-worker/repo.server';
export {
  internalApiBase,
  freshHeadlines,
  liveAnnouncement,
  defaultDeps,
  type BotAi,
  type BotLook,
  type BotDeps,
} from './bot-worker/deps.server';
export {
  forEachLimited,
  resetBotWorkerState,
  uniqueHandle,
  dressNewBot,
  runRefreshTick,
  maintainBotPool,
  runMaintainTick,
} from './bot-worker/pool.server';
export {
  reactionKey,
  loadReactionContext,
  reactionPmf,
  pickHeadline,
  withReactionLink,
  runFillTick,
  postAsBot,
  runPostTick,
  type ReactionContext,
} from './bot-worker/posts.server';
export {
  replyToComment,
  reactToComments,
  seedOnPost,
  seedBotConversation,
  seedAnnouncementThread,
  releaseQueuedComments,
  runReplyTick,
  answerDirectMessages,
} from './bot-worker/replies.server';

const BOT_MAINTAIN_QUEUE = 'bot-worker.maintain';
const BOT_POST_QUEUE = 'bot-worker.post';
const BOT_REPLY_QUEUE = 'bot-worker.reply';
const BOT_DM_QUEUE = 'bot-worker.dm';
const BOT_REFRESH_QUEUE = 'bot-worker.refresh';
const BOT_FILL_QUEUE = 'bot-worker.fill';
/** Hourly at :41, away from the other bot crons; returns at once during DeepSeek peak hours. */
const BOT_FILL_CRON = '41 * * * *';
export const BOT_QUEUES = [
  BOT_MAINTAIN_QUEUE,
  BOT_POST_QUEUE,
  BOT_REPLY_QUEUE,
  BOT_DM_QUEUE,
  BOT_REFRESH_QUEUE,
  BOT_FILL_QUEUE,
] as const;

/** Maintenance is checked every minute (the Go pool loop's settings poll). */
const BOT_MAINTAIN_CRON = '* * * * *';

// ─── registration ───────────────────────────────────────────────────────────

interface BossLike {
  createQueue: (name: string, options?: object) => Promise<unknown>;
  schedule: (name: string, cron: string, data: object, options: object) => Promise<unknown>;
  unschedule?: (name: string) => Promise<unknown>;
  work: (name: string, handler: () => Promise<void>) => Promise<unknown>;
  send?: (name: string, data: object, options?: object) => Promise<unknown>;
}

/**
 * Create the five queues, schedule their crons and attach the workers. With no
 * DEEPSEEK_API_KEY it idles like the Go worker did: nothing is registered, and
 * any schedule left from a run that had a key is removed.
 */
export async function registerBotWorkerJobs(
  boss: BossLike,
  deps?: Partial<BotDeps>,
): Promise<void> {
  if (!isRmharkAIConfigured()) {
    consoleLog.warn('bot_worker.idle', {
      reason: 'DEEPSEEK_API_KEY not set; no bots will be generated',
    });
    for (const q of BOT_QUEUES) {
      await boss.createQueue(q, { policy: 'exclusive' });
      await boss.unschedule?.(q).catch(() => undefined);
    }
    return;
  }
  const d = defaultDeps(deps);
  // Ticks swallow their own errors and must never retry (a retry could double-post); a post tick of
  // 60 slow generations can outlast pg-boss's 15 min default expiry.
  const queue = { policy: 'exclusive', retryLimit: 0, expireInSeconds: 30 * 60 };
  const jobs: { name: string; cron: string; run: () => Promise<unknown> }[] = [
    { name: BOT_MAINTAIN_QUEUE, cron: BOT_MAINTAIN_CRON, run: () => runMaintainTick(d) },
    { name: BOT_POST_QUEUE, cron: cronForInterval(d.cfg.postTickMs), run: () => runPostTick(d) },
    { name: BOT_REPLY_QUEUE, cron: cronForInterval(d.cfg.replyTickMs), run: () => runReplyTick(d) },
    { name: BOT_DM_QUEUE, cron: cronForInterval(d.cfg.dmTickMs), run: () => runDmTick(d) },
    { name: BOT_REFRESH_QUEUE, cron: BOT_REFRESH_CRON, run: () => runRefreshTick(d) },
    { name: BOT_FILL_QUEUE, cron: BOT_FILL_CRON, run: () => runFillTick(d) },
  ];
  for (const job of jobs) {
    await boss.createQueue(job.name, queue);
    await boss.schedule(job.name, job.cron, {}, { tz: 'UTC' });
    await boss.work(job.name, async () => {
      await isolated(d, 'bot_worker.tick_failed', async () => void (await job.run()));
    });
  }
  // The Go pool loop topped up immediately at start, before its first interval.
  await boss.send?.(BOT_MAINTAIN_QUEUE, {}).catch(() => undefined);
  // And the refresh run, so the first pass starts at deploy rather than at the next :23.
  await boss.send?.(BOT_REFRESH_QUEUE, {}).catch(() => undefined);
  d.log.info('bot_worker.scheduled', {
    post: cronForInterval(d.cfg.postTickMs),
    reply: cronForInterval(d.cfg.replyTickMs),
    dm: cronForInterval(d.cfg.dmTickMs),
    model: d.cfg.model,
    genConcurrency: d.cfg.genConcurrency,
  });
}
