/**
 * RMexcHange trader bots: the runner pass (R14). Deterministic, no LLM: each due bot evaluates its stored strategy
 * against public market data and places or cancels orders as itself, inside the caps.
 *
 * Skips everything when the kill switch is off, when rmx-server is unreachable, or when every market is closed; a
 * closed stock is simply not traded while crypto trades on. One bot's failure is logged and skipped, never the pass.
 */
import { orFallback } from '@/lib/errors/settle';
import { ExchangeUnavailableError } from '@/lib/exchange/client.server';
import { tradingDay, type TraderSettings } from './config';
import { evaluate, type Candle, type Headline, type PositionView, type SymbolView } from './evaluate';
import { RateWindow, nextLookDelaySec, planOrders, tierStrategy, type MarketSpec, type OpenOrder } from './execution';
import { effectiveDirection, parseStrategy, shortingAvailable } from './strategy';
import type { BotExchange, TraderRepo, TraderRow, TraderState } from './repo.server';

export interface RunnerLog {
  info(event: string, fields?: Record<string, unknown>): void;
  warn(event: string, fields?: Record<string, unknown>): void;
}

export interface RunnerDeps {
  repo: TraderRepo;
  ex: BotExchange;
  now: () => number;
  random: () => number;
  log: RunnerLog;
  /** The rate windows live across passes (one jobs worker runs the runner: the queue is exclusive). */
  windows: RunnerWindows;
}

export interface RunnerWindows {
  global: RateWindow;
  perBot: Map<string, RateWindow>;
  settings: TraderSettings | null;
}

export function newWindows(): RunnerWindows {
  const w: RunnerWindows = {
    global: new RateWindow(() => w.settings?.globalOrdersPerMin ?? 0),
    perBot: new Map(),
    settings: null,
  };
  return w;
}

function botWindow(w: RunnerWindows, botId: string): RateWindow {
  let r = w.perBot.get(botId);
  if (!r) {
    r = new RateWindow(() => w.settings?.botOrdersPerMin ?? 0);
    w.perBot.set(botId, r);
  }
  return r;
}

export type PassResult =
  | { skipped: 'disabled' | 'no_traders' | 'exchange_down' | 'market_closed' }
  | { bots: number; orders: number; cancels: number };

const tsMs = (t: number | string) => (typeof t === 'number' ? t : Date.parse(t));
const CANDLE_LOOKBACK_MS = 4 * 3_600_000;
const SEEN_NEWS_KEEP = 50;

async function forEachLimited(n: number, limit: number, fn: (i: number) => Promise<void>) {
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(limit, n) }, async () => {
      while (next < n) await fn(next++);
    }),
  );
}

/** One pass over every due bot. */
export async function runPass(d: RunnerDeps): Promise<PassResult> {
  const s = await d.repo.loadSettings();
  d.windows.settings = s;
  if (!s.enabled) return { skipped: 'disabled' };
  const now = d.now();
  const traders = (await d.repo.traders()).filter((t) => t.strategy !== null);
  if (traders.length === 0) return { skipped: 'no_traders' };

  let markets;
  try {
    markets = await d.ex.markets();
  } catch (e) {
    if (e instanceof ExchangeUnavailableError) return { skipped: 'exchange_down' };
    throw e;
  }
  if (markets.length === 0) return { skipped: 'exchange_down' };
  const open = new Map(markets.filter((m) => m.status === 'open').map((m) => [m.symbol, m]));
  if (open.size === 0) return { skipped: 'market_closed' };

  const due = traders.filter((t) => !t.nextLookAt || t.nextLookAt.getTime() <= now);
  const strategies = new Map(due.map((t) => [t.botId, parseStrategy(t.strategy)]));
  const wanted = new Set<string>();
  for (const p of strategies.values())
    if (p.ok) for (const sym of p.strategy.symbols) if (open.has(sym)) wanted.add(sym);

  // Public market data, read once per pass for every symbol a due bot trades.
  const views = new Map<string, SymbolView>();
  const specs = new Map<string, MarketSpec>();
  try {
    for (const sym of wanted) {
      const [t, cs] = await Promise.all([d.ex.ticker(sym), d.ex.candles(sym, now - CANDLE_LOOKBACK_MS)]);
      if (!t) continue;
      const candles: Candle[] = cs
        .map((c) => ({ t: tsMs(c.t), o: +c.o, h: +c.h, l: +c.l, c: +c.c }))
        .sort((a, b) => a.t - b.t);
      views.set(sym, {
        symbol: sym,
        candles,
        bid: t.bid === null ? null : +t.bid,
        ask: t.ask === null ? null : +t.ask,
        last: t.last === null ? null : +t.last,
      });
      const m = open.get(sym)!;
      specs.set(sym, { tickSize: m.tickSize, qtyDecimals: m.qtyDecimals });
    }
  } catch (e) {
    if (e instanceof ExchangeUnavailableError) return { skipped: 'exchange_down' };
    throw e;
  }
  const news: Headline[] = (await orFallback(d.ex.news(50), [], { source: 'exchange-bots:news' })).map((n) => ({
    id: n.id,
    ts: tsMs(n.ts),
    symbols: n.symbols,
  }));

  let orders = 0;
  let cancels = 0;
  let bots = 0;
  await forEachLimited(due.length, 4, async (i) => {
    const t = due[i]!;
    try {
      const r = await runBot(d, s, t, strategies.get(t.botId)!, views, specs, news, now);
      if (r) {
        bots++;
        orders += r.orders;
        cancels += r.cancels;
      }
    } catch (e) {
      d.log.warn('exchange_bots.bot_failed', { bot: t.botId, err: (e as Error)?.message });
    }
  });
  return { bots, orders, cancels };
}

async function runBot(
  d: RunnerDeps,
  s: TraderSettings,
  t: TraderRow,
  parsed: ReturnType<typeof parseStrategy>,
  views: Map<string, SymbolView>,
  specs: Map<string, MarketSpec>,
  news: Headline[],
  now: number,
): Promise<{ orders: number; cancels: number } | null> {
  if (!parsed.ok) return null;
  const account = await d.ex.account(t.botId);
  if (!account) return null;
  const direction = effectiveDirection(parsed.strategy, shortingAvailable(account));
  const strategy = tierStrategy(parsed.strategy, t.tier, t.liquidity);
  const equity = Number(account.equity);
  const available =
    typeof account.available === 'string' ? Number(account.available) : Number(account.cash) - Number(account.reserved);

  // Position open times: the first look that sees a position stamps it; flat clears it.
  const state: TraderState = { ...t.state, openedAt: { ...(t.state.openedAt ?? {}) } };
  const positions = new Map<string, PositionView>();
  for (const p of account.positions) {
    const qty = Number(p.qty);
    if (qty === 0) continue;
    state.openedAt![p.symbol] ??= now;
    positions.set(p.symbol, { qty, avgPx: Number(p.avgPx), openedAt: state.openedAt![p.symbol]! });
  }
  for (const sym of Object.keys(state.openedAt!)) if (!positions.has(sym)) delete state.openedAt![sym];

  const open: OpenOrder[] = (await d.ex.openOrders(t.botId)).map((o) => ({
    id: o.id,
    symbol: o.symbol,
    side: o.side,
    price: o.price ? Number(o.price) : null,
    qty: Number(o.qty) - Number(o.filledQty ?? 0),
  }));

  const mine = new Map([...views].filter(([sym]) => strategy.symbols.includes(sym)));
  const intents = evaluate(strategy, {
    now,
    equity,
    direction,
    views: mine,
    positions,
    news,
    seenNews: new Set(state.seenNews ?? []),
    rnd: d.random,
  });
  const plan = planOrders({
    intents,
    strategy,
    tier: t.tier,
    equity,
    freeCash: available,
    direction,
    views: mine,
    specs,
    positions,
    openOrders: open,
    caps: s,
    rnd: d.random,
  });

  const w = botWindow(d.windows, t.botId);
  let placed = 0;
  let cancelled = 0;
  for (const id of plan.cancels) {
    if (!d.windows.global.take(d.now())) break;
    const r = await d.ex.cancel(t.botId, id);
    if (r.ok) cancelled++;
  }
  for (const o of plan.orders) {
    const at = d.now();
    // Per-bot first, so one busy bot does not use up the global budget it could not spend. Both slots are taken
    // before any await: bots run concurrently, and a check-then-await-then-take would let them overshoot the cap.
    if (w.count(at) >= s.botOrdersPerMin || !d.windows.global.take(at)) break;
    w.take(at);
    if (!(await d.ex.orderAllowed(t.botId))) break;
    const r = await d.ex.place(t.botId, o);
    if (r.ok) placed++;
    else d.log.info('exchange_bots.order_refused', { bot: t.botId, code: r.code });
  }
  const seen = new Set(state.seenNews ?? []);
  for (const it of intents) if (it.kind === 'enter' && it.newsId) seen.add(it.newsId);
  state.seenNews = [...seen].slice(-SEEN_NEWS_KEEP);

  const day = tradingDay(now);
  await d.repo.updateTrader(t.botId, {
    state,
    equity: account.equity,
    nextLookAt: new Date(now + nextLookDelaySec(strategy, t.tier, d.random) * 1000),
    ordersDay: day,
    ordersToday: (t.ordersDay === day ? t.ordersToday : 0) + placed,
  });
  return { orders: placed, cancels: cancelled };
}
