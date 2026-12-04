/**
 * RMexcHange trader bots: the strategy menu (R14).
 *
 * The LLM never writes code. It picks one of a fixed set of strategy kinds and fills in its parameters as strict JSON,
 * which is parsed here: unknown keys, unknown kinds, out-of-range numbers and unknown symbols are refused, and the bot
 * keeps its previous strategy (or none). Pure and client-safe.
 */
import { z } from 'zod';
import { INSTRUMENTS } from '@features/rmexchange/engine/instruments';

export const STRATEGY_KINDS = [
  'momentum',
  'mean_reversion',
  'breakout',
  'news_reactive',
  'dip_buyer',
  'rebalancer',
  'passive_lp',
  'vibes',
] as const;
export type StrategyKind = (typeof STRATEGY_KINDS)[number];

const TRADABLE = new Set(INSTRUMENTS.map((i) => i.symbol));
const symbol = z.string().refine((s) => TRADABLE.has(s), 'Unknown symbol');
const pct = (min: number, max: number) => z.number().finite().min(min).max(max);
const int = (min: number, max: number) => z.number().int().min(min).max(max);

/** What every kind shares: what it trades, how big, how long, and how often it looks. */
const risk = {
  symbols: z.array(symbol).min(1).max(5),
  /**
   * `long_short` is honoured only once the account API reports margin fields (`shortingAvailable`); until then it runs
   * long-only.
   */
  direction: z.enum(['long_only', 'long_short']).default('long_only'),
  /** One order's notional as a % of equity. */
  orderPctEquity: pct(0.2, 20),
  /** The largest position in one symbol as a % of equity (the admin cap applies on top). */
  maxPositionPct: pct(1, 60),
  holdingMinutes: int(1, 10_080),
  stopLossPct: pct(0.2, 50),
  takeProfitPct: pct(0.2, 100),
  /** How often the bot looks at the market. */
  actEverySec: int(15, 3_600),
  /** Rest limit orders at or inside the touch, or cross the spread. */
  orderStyle: z.enum(['resting_limit', 'marketable']),
  /** One line in the bot's own words, shown to admins and handed to the poster. */
  note: z.string().max(200).default(''),
};

const lookbackMin = int(2, 240);

export const strategySchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('momentum'), ...risk, lookbackMin, thresholdPct: pct(0.05, 10) }).strict(),
  z.object({ kind: z.literal('mean_reversion'), ...risk, lookbackMin, zEntry: pct(0.5, 4) }).strict(),
  z.object({ kind: z.literal('breakout'), ...risk, lookbackMin, bufferPct: pct(0, 5) }).strict(),
  z
    .object({
      kind: z.literal('news_reactive'),
      ...risk,
      reactWithinMin: int(1, 120),
      /** Fade the first move (overreaction mean reversion) instead of following it. */
      fade: z.boolean(),
      /** Ignore moves smaller than this since the headline. */
      minMovePct: pct(0.05, 10),
    })
    .strict(),
  z.object({ kind: z.literal('dip_buyer'), ...risk, lookbackMin, dropPct: pct(0.2, 30) }).strict(),
  z
    .object({
      kind: z.literal('rebalancer'),
      ...risk,
      /** Target weights of equity per symbol; must cover only `symbols` and sum to at most 1. */
      weights: z.record(z.string(), pct(0, 1)),
      bandPct: pct(0.5, 20),
    })
    .strict(),
  z
    .object({
      kind: z.literal('passive_lp'),
      ...risk,
      halfSpreadBps: pct(1, 300),
      levels: int(1, 3),
      /** Stop quoting the side that would grow inventory past this % of equity. */
      inventoryLimitPct: pct(1, 40),
    })
    .strict(),
  z.object({ kind: z.literal('vibes'), ...risk, tradeProb: pct(0, 1) }).strict(),
]);

export type Strategy = z.infer<typeof strategySchema>;

function crossChecks(s: Strategy): string | null {
  if (new Set(s.symbols).size !== s.symbols.length) return 'Duplicate symbols';
  if (s.kind === 'rebalancer') {
    const keys = Object.keys(s.weights);
    if (keys.some((k) => !s.symbols.includes(k))) return 'A weight names a symbol outside `symbols`';
    if (Object.values(s.weights).reduce((a, b) => a + b, 0) > 1.0001) return 'Weights sum past 1';
  }
  if (s.kind === 'passive_lp' && s.orderStyle !== 'resting_limit') return 'A liquidity provider rests limit orders';
  return null;
}

export type ParseOutcome = { ok: true; strategy: Strategy } | { ok: false; error: string };

/** Pull the JSON object out of a model reply (fenced or not) and validate it. Never throws. */
export function parseStrategy(raw: unknown): ParseOutcome {
  let value = raw;
  if (typeof raw === 'string') {
    const fenced = raw.match(/```(?:json)?\s*([\s\S]*?)```/i);
    const body = fenced ? fenced[1]! : raw;
    const start = body.indexOf('{');
    const end = body.lastIndexOf('}');
    if (start === -1 || end <= start) return { ok: false, error: 'No JSON object' };
    try {
      value = JSON.parse(body.slice(start, end + 1));
    } catch {
      return { ok: false, error: 'Invalid JSON' };
    }
  }
  const r = strategySchema.safeParse(value);
  if (!r.success) return { ok: false, error: r.error.issues[0]?.message ?? 'Invalid strategy' };
  const bad = crossChecks(r.data);
  return bad ? { ok: false, error: bad } : { ok: true, strategy: r.data };
}

/** Whether a kind rests orders on the book (counts toward the liquidity share). */
export function restsLiquidity(s: Strategy): boolean {
  return s.kind === 'passive_lp' || s.orderStyle === 'resting_limit';
}

/**
 * Whether the account API reports margin fields (`marginUsed`, `marginStatus`, optional in `accountResponse` since
 * #2015), i.e. this exchange has shorting switched on. Until it does, every strategy runs long-only.
 */
export function shortingAvailable(account: Record<string, unknown>): boolean {
  return ['marginStatus', 'marginUsed'].some((k) => k in account);
}

/** The direction a strategy actually runs with: long-only until shorting is live. */
export function effectiveDirection(s: Strategy, shorting: boolean): Strategy['direction'] {
  return shorting ? s.direction : 'long_only';
}

/** A strategy for a bot whose LLM call failed or is out of budget: small, slow and safe. */
export function fallbackStrategy(symbols: string[], provideLiquidity: boolean): Strategy {
  const base = {
    symbols: symbols.slice(0, 2),
    direction: 'long_only' as const,
    orderPctEquity: 2,
    maxPositionPct: 10,
    holdingMinutes: 120,
    stopLossPct: 4,
    takeProfitPct: 6,
    actEverySec: 120,
    note: '',
  };
  return provideLiquidity
    ? { kind: 'passive_lp', ...base, orderStyle: 'resting_limit', halfSpreadBps: 25, levels: 1, inventoryLimitPct: 10 }
    : { kind: 'mean_reversion', ...base, orderStyle: 'resting_limit', lookbackMin: 30, zEntry: 2 };
}

/** The menu as the LLM sees it: kinds, their parameters and bounds, in one compact block. */
export const STRATEGY_MENU = `Pick exactly one "kind" and fill every field. Numbers must be inside the ranges. No other keys.
Common fields (all kinds):
  symbols: 1-5 symbols from the markets list
  direction: "long_only" or "long_short" (short selling may not be available; long_short then runs long-only)
  orderPctEquity: 0.2-20 (one order's size, % of equity)
  maxPositionPct: 1-60 (largest position in one symbol, % of equity)
  holdingMinutes: 1-10080 (how long you mean to hold a position)
  stopLossPct: 0.2-50, takeProfitPct: 0.2-100 (from entry)
  actEverySec: 15-3600 (how often you look at the market)
  orderStyle: "resting_limit" (rest bids/asks on the book) or "marketable" (cross the spread)
  note: one short line, your own words, about the plan (max 200 chars)
Kinds and their extra fields:
  momentum: lookbackMin 2-240, thresholdPct 0.05-10 (buy after a rise this big over the lookback)
  mean_reversion: lookbackMin 2-240, zEntry 0.5-4 (buy when price is this many std devs below its mean)
  breakout: lookbackMin 2-240, bufferPct 0-5 (buy above the lookback high plus the buffer)
  news_reactive: reactWithinMin 1-120, fade true/false (fade the first move or follow it), minMovePct 0.05-10
  dip_buyer: lookbackMin 2-240, dropPct 0.2-30 (buy after a drop this big from the lookback high)
  rebalancer: weights {symbol: 0-1} over your symbols, summing to at most 1; bandPct 0.5-20
  passive_lp: halfSpreadBps 1-300, levels 1-3, inventoryLimitPct 1-40 (rest a bid and an ask around the mid; orderStyle must be "resting_limit")
  vibes: tradeProb 0-1 (chance of a random small trade each look)`;
