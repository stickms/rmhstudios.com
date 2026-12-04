/**
 * RMexcHange trader bots: the database and the exchange, behind two small interfaces so the ticks run in tests without
 * either (R14).
 *
 * The exchange side is the member path, not a back door: market data is read anonymously (as a signed-out visitor
 * reads it), and account reads, orders and cancels go to rmx-server as the bot's own user id through the same
 * `rmxRequest` the `/api/v1/exchange/*` routes forward with, after the same per-member order limit those routes apply
 * (`exchange-trade`, 20 per 2 s). rmx-server then applies the member rules itself: fees, STP, sessions, seasons.
 */
import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { rmxRequest } from '@/lib/exchange/client.server';
import {
  accountResponse,
  candlesResponse,
  fillsResponse,
  marketsResponse,
  newsResponse,
  order as orderSchema,
  ordersResponse,
  tickerResponse,
  type NewOrder,
} from '@/lib/exchange/contracts';
import { checkRateLimit } from '@/lib/rate-limit.server';
import { isTraderPersona } from './planner-persona';
import { DEFAULT_TRADER_SETTINGS, clampTraderSettings, type Tier, type TraderSettings } from './config';
import type { z } from 'zod';

export interface TraderState {
  /** When the bot opened its position in each symbol (epoch ms). */
  openedAt?: Record<string, number>;
  /** Headline ids the bot already traded on (newest last, capped). */
  seenNews?: string[];
  /** Sell order ids of round trips the bot already posted. */
  shared?: string[];
}

export interface TraderRow {
  botId: string;
  tier: Tier;
  liquidity: boolean;
  poster: boolean;
  persona: boolean;
  strategy: unknown;
  strategyKind: string | null;
  strategyDay: string | null;
  strategyAt: Date | null;
  state: TraderState;
  nextLookAt: Date | null;
  ordersDay: string | null;
  ordersToday: number;
  equity: string | null;
  lastPostAt: Date | null;
  createdAt: Date;
}

export type TraderPatch = Partial<Omit<TraderRow, 'botId' | 'createdAt'>>;

export interface RosterEntry {
  botId: string;
  tier: Tier;
  liquidity: boolean;
  poster: boolean;
  persona: boolean;
}

export interface TraderRepo {
  loadSettings(): Promise<TraderSettings>;
  traders(): Promise<TraderRow[]>;
  updateTrader(botId: string, patch: TraderPatch): Promise<void>;
  /** Every unbanned bot user (the pool), oldest first; `trader` marks a minted trader persona. */
  poolBots(): Promise<{ id: string; trader: boolean }[]>;
  upsertRoster(rows: RosterEntry[]): Promise<void>;
  removeTraders(botIds: string[]): Promise<void>;
  /** Spend one LLM call of today's budget; false when the budget is used up. Atomic across workers. */
  takeLlmCall(day: string, cap: number): Promise<boolean>;
  llmCallsToday(day: string): Promise<number>;
  botPersona(botId: string): Promise<string>;
}

export const prismaTraderRepo: TraderRepo = {
  async loadSettings() {
    const r = await prisma.botWorkerSettings.findUnique({ where: { id: 'default' } });
    if (!r) return DEFAULT_TRADER_SETTINGS;
    return clampTraderSettings({
      enabled: r.tradersEnabled,
      sharePct: r.traderSharePct,
      personas: r.traderPersonas,
      posters: r.traderPosters,
      tierSloppyPct: r.traderTierSloppyPct,
      tierAveragePct: r.traderTierAveragePct,
      tierSkilledPct: r.traderTierSkilledPct,
      botOrdersPerMin: r.traderBotOrdersPerMin,
      maxOpenOrders: r.traderMaxOpenOrders,
      maxPositionPct: r.traderMaxPositionPct,
      globalOrdersPerMin: r.traderGlobalOrdersPerMin,
      llmCallsPerDay: r.traderLlmCallsPerDay,
    });
  },
  async traders() {
    // bounded: one row per trading bot, at most the bot pool's size (capped at 1000 by its settings) plus 20 personas.
    // A banned bot stops at once, before the next roster sync removes its row.
    const rows = await prisma.exchangeBotTrader.findMany({
      where: { bot: { OR: [{ bannedUntil: null }, { bannedUntil: { lt: new Date() } }] } },
      orderBy: { createdAt: 'asc' },
    });
    return rows.map((r) => ({ ...r, tier: r.tier as Tier, state: (r.state ?? {}) as TraderState }));
  },
  async updateTrader(botId, patch) {
    const { strategy, state, ...rest } = patch;
    await prisma.exchangeBotTrader.update({
      where: { botId },
      data: {
        ...rest,
        ...(strategy !== undefined
          ? { strategy: strategy === null ? Prisma.DbNull : (strategy as Prisma.InputJsonValue) }
          : {}),
        ...(state !== undefined ? { state: state as Prisma.InputJsonValue } : {}),
      },
    });
  },
  async poolBots() {
    // bounded: the bot pool, capped at 1000 by BOT_SETTINGS_BOUNDS.targetBotCount.
    const rows = await prisma.user.findMany({
      where: { isBot: true, OR: [{ bannedUntil: null }, { bannedUntil: { lt: new Date() } }] },
      orderBy: { createdAt: 'asc' },
      select: { id: true, botPersona: true },
    });
    return rows.map((r) => ({ id: r.id, trader: isTraderPersona(r.botPersona ?? '') }));
  },
  async upsertRoster(rows) {
    for (const r of rows) {
      await prisma.exchangeBotTrader.upsert({
        where: { botId: r.botId },
        create: r,
        update: { tier: r.tier, liquidity: r.liquidity, poster: r.poster },
      });
    }
  },
  async removeTraders(botIds) {
    if (botIds.length) await prisma.exchangeBotTrader.deleteMany({ where: { botId: { in: botIds } } });
  },
  async takeLlmCall(day, cap) {
    // A new day resets the counter (one row wins the reset), then a guarded increment spends one call.
    await prisma.botWorkerSettings.updateMany({
      where: { id: 'default', OR: [{ traderLlmDay: null }, { traderLlmDay: { not: day } }] },
      data: { traderLlmDay: day, traderLlmCalls: 0 },
    });
    const r = await prisma.botWorkerSettings.updateMany({
      where: { id: 'default', traderLlmDay: day, traderLlmCalls: { lt: cap } },
      data: { traderLlmCalls: { increment: 1 } },
    });
    return r.count === 1;
  },
  async llmCallsToday(day) {
    const r = await prisma.botWorkerSettings.findUnique({
      where: { id: 'default' },
      select: { traderLlmDay: true, traderLlmCalls: true },
    });
    return r?.traderLlmDay === day ? r.traderLlmCalls : 0;
  },
  async botPersona(botId) {
    const r = await prisma.user.findFirst({ where: { id: botId, isBot: true }, select: { botPersona: true } });
    return r?.botPersona ?? '';
  },
};

// ─── the exchange ─────────────────────────────────────────────────────────

/** The account as rmx-server sends it, keeping fields the contract does not know yet (margin, once shorting lands). */
const accountLoose = accountResponse.loose();
export type BotAccount = z.infer<typeof accountLoose>;
export type Market = z.infer<typeof marketsResponse>[number];
export type Ticker = z.infer<typeof tickerResponse>;
export type CandleRow = z.infer<typeof candlesResponse>[number];
export type NewsRow = z.infer<typeof newsResponse>[number];
export type OrderRow = z.infer<typeof orderSchema>;
export type FillRow = z.infer<typeof fillsResponse>[number];

export type ExchangeResult<T> = { ok: true; data: T } | { ok: false; code: string };

/** Throws `ExchangeUnavailableError` when rmx-server is down, like every member route. */
export interface BotExchange {
  markets(): Promise<Market[]>;
  ticker(symbol: string): Promise<Ticker | null>;
  candles(symbol: string, from: number): Promise<CandleRow[]>;
  news(limit: number): Promise<NewsRow[]>;
  account(botId: string): Promise<BotAccount | null>;
  openOrders(botId: string): Promise<OrderRow[]>;
  fills(botId: string, limit: number): Promise<FillRow[]>;
  /** The member order limit; false means the bot waits like a member would after a 429. */
  orderAllowed(botId: string): Promise<boolean>;
  place(botId: string, order: NewOrder): Promise<ExchangeResult<OrderRow>>;
  cancel(botId: string, orderId: string): Promise<ExchangeResult<null>>;
  cancelAll(botId: string): Promise<void>;
}

async function read<S extends z.ZodType>(
  path: string,
  userId: string | null,
  schema: S,
  query?: Record<string, string | number | undefined>,
) {
  const r = await rmxRequest({ method: 'GET', path, userId, query }, schema);
  return r.ok ? (r.data as z.infer<S>) : null;
}

export const rmxBotExchange: BotExchange = {
  markets: async () => (await read('/v1/markets', null, marketsResponse)) ?? [],
  ticker: (symbol) => read(`/v1/markets/${symbol}/ticker`, null, tickerResponse),
  candles: async (symbol, from) =>
    (await read(`/v1/markets/${symbol}/candles`, null, candlesResponse, { interval: '1m', from, limit: 1000 })) ?? [],
  news: async (limit) => (await read('/v1/news', null, newsResponse, { limit })) ?? [],
  account: (botId) => read('/v1/account', botId, accountLoose),
  openOrders: async (botId) => (await read('/v1/orders', botId, ordersResponse, { status: 'open', limit: 100 })) ?? [],
  fills: async (botId, limit) => (await read('/v1/fills', botId, fillsResponse, { limit })) ?? [],
  async orderAllowed(botId) {
    // The same bucket `exchangeHandler('trade')` charges a member's session (lib/exchange/api.server.ts LIMITS.trade).
    const rl = await checkRateLimit(`user:${botId}`, {
      limit: 20,
      windowMs: 2_000,
      prefix: 'exchange-trade',
      applyMultiplier: false,
    });
    return rl.allowed;
  },
  async place(botId, order) {
    const r = await rmxRequest({ method: 'POST', path: '/v1/orders', body: order, userId: botId }, orderSchema);
    return r.ok ? { ok: true, data: r.data } : { ok: false, code: r.code };
  },
  async cancel(botId, orderId) {
    const r = await rmxRequest({ method: 'DELETE', path: `/v1/orders/${orderId}`, userId: botId }, null);
    return r.ok ? { ok: true, data: null } : { ok: false, code: r.code };
  },
  async cancelAll(botId) {
    await rmxRequest({ method: 'DELETE', path: '/v1/orders', userId: botId }, null);
  },
};
