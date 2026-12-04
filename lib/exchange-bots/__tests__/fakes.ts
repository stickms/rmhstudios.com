/** In-memory stand-ins for the trader repo and the exchange, shared by the runner, planner and poster tests. */
import { vi } from 'vitest';
import { DEFAULT_TRADER_SETTINGS, type TraderSettings } from '../config';
import type { BotAccount, BotExchange, Market, OrderRow, TraderRepo, TraderRow } from '../repo.server';
import type { NewOrder } from '@/lib/exchange/contracts';

export const NOW = Date.UTC(2026, 11, 4, 15, 0); // a Friday, 10:00 in New York, off-peak for DeepSeek

export function trader(botId: string, over: Partial<TraderRow> = {}): TraderRow {
  return {
    botId,
    tier: 'average',
    liquidity: false,
    poster: false,
    persona: false,
    strategy: null,
    strategyKind: null,
    strategyDay: null,
    strategyAt: null,
    state: {},
    nextLookAt: null,
    ordersDay: null,
    ordersToday: 0,
    equity: null,
    lastPostAt: null,
    createdAt: new Date(NOW - 86_400_000),
    ...over,
  };
}

export function fakeRepo(rows: TraderRow[], settings: Partial<TraderSettings> = {}, pool: string[] = []) {
  const s: TraderSettings = { ...DEFAULT_TRADER_SETTINGS, enabled: true, ...settings };
  const llm = { day: '', calls: 0 };
  const repo: TraderRepo & { rows: TraderRow[]; llm: typeof llm } = {
    rows,
    llm,
    loadSettings: async () => s,
    traders: async () => rows.map((r) => ({ ...r })),
    async updateTrader(botId, patch) {
      const r = rows.find((x) => x.botId === botId);
      if (r) Object.assign(r, patch);
    },
    poolBots: async () => pool.map((id) => ({ id, trader: id.startsWith('p') })),
    async upsertRoster(entries) {
      for (const e of entries) {
        const r = rows.find((x) => x.botId === e.botId);
        if (r) Object.assign(r, { tier: e.tier, liquidity: e.liquidity, poster: e.poster });
        else rows.push(trader(e.botId, e));
      }
    },
    async removeTraders(ids) {
      for (const id of ids)
        rows.splice(
          rows.findIndex((r) => r.botId === id),
          1,
        );
    },
    async takeLlmCall(day, cap) {
      if (llm.day !== day) Object.assign(llm, { day, calls: 0 });
      if (llm.calls >= cap) return false;
      llm.calls++;
      return true;
    },
    llmCallsToday: async (day) => (llm.day === day ? llm.calls : 0),
    botPersona: async () => 'THEME: trading.',
  };
  return repo;
}

export const market = (
  symbol: string,
  status: 'open' | 'closed' = 'open',
  kind: 'stock' | 'crypto' = 'stock',
): Market => ({
  symbol,
  name: symbol,
  kind,
  sector: kind === 'crypto' ? 'crypto' : 'tech',
  tickSize: '0.01',
  qtyDecimals: kind === 'crypto' ? 4 : 0,
  status,
  nextChange: null,
});

export function account(over: Partial<BotAccount> = {}): BotAccount {
  return {
    cash: '100000.00',
    reserved: '0.00',
    equity: '100000.00',
    positions: [],
    season: { id: '1', startsAt: 0, endsAt: 1 },
    feeTier: 0,
    volume30d: '0',
    nextTierAt: null,
    ...over,
  } as BotAccount;
}

/** A market where every symbol trades flat at 100.00 with a one-cent spread. */
export function fakeExchange(markets: Market[], over: Partial<BotExchange> = {}) {
  const placed: { botId: string; order: NewOrder }[] = [];
  const cancelled: { botId: string; id: string }[] = [];
  let next = 1;
  const ex: BotExchange & { placed: typeof placed; cancelled: typeof cancelled } = {
    placed,
    cancelled,
    markets: async () => markets,
    ticker: async (symbol) => ({
      symbol,
      last: '100.00',
      bid: '99.99',
      ask: '100.01',
      bidSize: '10',
      askSize: '10',
      sessionOpen: true,
      high: '101',
      low: '99',
      volume: '1000',
      change: '0',
      changePct: '0.00',
      ts: NOW,
    }),
    candles: async () =>
      Array.from({ length: 30 }, (_, i) => ({
        t: NOW - (30 - i) * 60_000,
        o: '100',
        h: '100.1',
        l: '99.9',
        c: '100',
        v: '10',
      })),
    news: async () => [],
    account: async () => account(),
    openOrders: async () => [],
    fills: async () => [],
    orderAllowed: async () => true,
    place: vi.fn(async (botId: string, order: NewOrder) => {
      placed.push({ botId, order });
      const row: OrderRow = {
        id: String(next++),
        symbol: order.symbol,
        side: order.side,
        type: order.type,
        qty: order.qty,
        tif: order.tif,
        status: 'open',
      };
      return { ok: true as const, data: row };
    }),
    cancel: vi.fn(async (botId: string, id: string) => {
      cancelled.push({ botId, id });
      return { ok: true as const, data: null };
    }),
    cancelAll: vi.fn(async () => undefined),
    ...over,
  };
  return ex;
}

export const silentLog = { info: () => undefined, warn: () => undefined };

/** A strategy that buys every look (vibes, certain). */
export const alwaysBuy = {
  kind: 'vibes',
  tradeProb: 1,
  symbols: ['PEAR'],
  orderPctEquity: 1,
  maxPositionPct: 20,
  holdingMinutes: 600,
  stopLossPct: 5,
  takeProfitPct: 8,
  actEverySec: 15,
  orderStyle: 'marketable',
};
