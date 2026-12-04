/**
 * RMexcHange trader bots: the pg-boss jobs (R14), an opt-in extension of the RMHark bot worker.
 *
 *   exchange-bots.run    every minute, two runner passes 30 s apart (pg-boss cron is one-minute granular): due bots
 *                        evaluate their strategies and trade. No LLM.
 *   exchange-bots.plan   every 10 minutes: sync the roster (pool share, personas, tiers, liquidity roles, posters) and
 *                        design or revise strategies inside the daily LLM budget.
 *   exchange-bots.post   every 15 minutes: posters share their real trades.
 *
 * Every queue is `exclusive` with no retries, like the bot worker's ticks: a pass that is still running is not stacked,
 * and a failure is logged, never retried (a retry could double-trade or double-post). All three return at once while
 * the admin kill switch is off (the default). Idles without DEEPSEEK_API_KEY or RMX_INTERNAL_SECRET.
 */
import { orFallback } from '@/lib/errors/settle';
import { prisma } from '@/lib/prisma.server';
import { rmxSecret } from '@/lib/exchange/client.server';
import { buildTradeSnapshot, underShareCap } from '@/lib/exchange/trade-share.server';
import { HUMAN_TEXT_RULES, NEWS_HARD_LIMITS, chat, isRmharkAIConfigured } from '@/lib/rmhark-ai/generate.server';
import { MAX_POST_CHARS, botPromptPersona, cleanGeneratedText, humanizeBotText } from '@/lib/rmhark-ai/persona';
import { prismaTraderRepo, rmxBotExchange } from './repo.server';
import { newWindows, runPass, type RunnerLog } from './runner.server';
import { designStrategies, mintTraderPersona, syncRoster, type PlannerDeps } from './planner.server';
import { runPostTick, type PosterDeps } from './posts.server';

export const EXCHANGE_BOTS_RUN_QUEUE = 'exchange-bots.run';
export const EXCHANGE_BOTS_PLAN_QUEUE = 'exchange-bots.plan';
export const EXCHANGE_BOTS_POST_QUEUE = 'exchange-bots.post';
const QUEUES = [EXCHANGE_BOTS_RUN_QUEUE, EXCHANGE_BOTS_PLAN_QUEUE, EXCHANGE_BOTS_POST_QUEUE] as const;

/** Runner passes per minute (the job sleeps between them). */
export const PASSES_PER_MINUTE = 2;

const log: RunnerLog = {
  info: (event, fields) =>
    void process.stdout.write(JSON.stringify({ level: 'info', service: 'jobs', event, ...fields }) + '\n'),
  warn: (event, fields) => console.warn(JSON.stringify({ level: 'warn', service: 'jobs', event, ...fields })),
};

const llm = (system: string, user: string) =>
  chat(
    [
      { role: 'system', content: system },
      { role: 'user', content: user },
    ],
    { maxTokens: 600, temperature: 0.9 },
  );

async function writePost(botId: string, persona: string, brief: string): Promise<string> {
  const p = botPromptPersona(persona, botId);
  const system = [
    'You are roleplaying as a specific person posting on social media about their own trading on RMexcHange, a simulated exchange. Stay completely in character.',
    'Never reveal or hint that you are an AI, a bot, or generated. You are just a person.',
    NEWS_HARD_LIMITS,
    HUMAN_TEXT_RULES,
    'Never give financial advice to others. Never invent a trade, a price, a percentage or an amount.',
    'Follow this persona exactly, including the VOICE rules:',
    '',
    p,
  ].join('\n');
  const raw = await chat(
    [
      { role: 'system', content: system },
      { role: 'user', content: brief },
    ],
    { maxTokens: 200, temperature: 1.0 },
  );
  return humanizeBotText(cleanGeneratedText(raw, MAX_POST_CHARS), p);
}

interface BossLike {
  createQueue: (name: string, options?: object) => Promise<unknown>;
  schedule: (name: string, cron: string, data: object, options: object) => Promise<unknown>;
  unschedule?: (name: string) => Promise<unknown>;
  work: (name: string, handler: () => Promise<void>) => Promise<unknown>;
}

export async function registerExchangeBotJobs(boss: BossLike): Promise<void> {
  if (!isRmharkAIConfigured() || !rmxSecret()) {
    log.warn('exchange_bots.idle', { reason: 'DEEPSEEK_API_KEY or RMX_INTERNAL_SECRET not set' });
    for (const q of QUEUES) {
      await boss.createQueue(q, { policy: 'exclusive' });
      if (boss.unschedule) await orFallback(boss.unschedule(q), undefined, { source: 'exchange-bots:unschedule' });
    }
    return;
  }
  const windows = newWindows();
  const now = () => Date.now();
  const repo = prismaTraderRepo;
  const ex = rmxBotExchange;
  const planner: PlannerDeps = {
    repo,
    ex,
    now,
    log,
    llm,
    async mintPersona(n) {
      const { defaultDeps } = await import('@/lib/rmhark-ai/bot-worker.server');
      return mintTraderPersona(defaultDeps(), n);
    },
  };
  const poster: PosterDeps = {
    repo,
    ex,
    now,
    random: Math.random,
    log,
    write: writePost,
    shares: {
      build: (botId, ref) => buildTradeSnapshot(botId, ref),
      underCap: (botId) => underShareCap(botId),
      async insert(botId, content, card) {
        const row = await prisma.rMHark.create({
          data: {
            userId: botId,
            content,
            imageUrls: [],
            hasTrade: !!card,
            ...(card ? { tradeShare: { create: { ...card, userId: botId, showAmount: true } } } : {}),
          },
          select: { id: true },
        });
        await prisma.user.update({ where: { id: botId }, data: { botLastPostAt: new Date() } });
        return row.id;
      },
    },
  };
  const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

  const queue = { policy: 'exclusive', retryLimit: 0, expireInSeconds: 10 * 60 };
  const jobs: { name: string; cron: string; run: () => Promise<unknown> }[] = [
    {
      name: EXCHANGE_BOTS_RUN_QUEUE,
      cron: '* * * * *',
      async run() {
        for (let i = 0; i < PASSES_PER_MINUTE; i++) {
          const started = Date.now();
          const r = await runPass({ repo, ex, now, random: Math.random, log, windows });
          if ('skipped' in r) return; // off, down or closed: the next minute looks again
          if (r.orders || r.cancels) log.info('exchange_bots.pass', r);
          if (i < PASSES_PER_MINUTE - 1) await sleep(Math.max(0, 60_000 / PASSES_PER_MINUTE - (Date.now() - started)));
        }
      },
    },
    {
      name: EXCHANGE_BOTS_PLAN_QUEUE,
      cron: '*/10 * * * *',
      async run() {
        const s = await repo.loadSettings();
        if (!s.enabled) return;
        const roster = await syncRoster(planner, s);
        await designStrategies(planner, s, roster.length);
      },
    },
    {
      name: EXCHANGE_BOTS_POST_QUEUE,
      cron: '7,22,37,52 * * * *',
      run: async () => runPostTick(poster, await repo.loadSettings()),
    },
  ];
  for (const job of jobs) {
    await boss.createQueue(job.name, queue);
    await boss.schedule(job.name, job.cron, {}, { tz: 'UTC' });
    await boss.work(job.name, async () => {
      try {
        await job.run();
      } catch (e) {
        log.warn('exchange_bots.tick_failed', { queue: job.name, err: (e as Error)?.message });
      }
    });
  }
}
