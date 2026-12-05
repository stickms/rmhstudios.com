/**
 * RMexcHange contracts: zod schemas for every request the edge forwards to rmx-server and every response it
 * passes back (spec "Internal HTTP API"). Pure, so the UI, the routes and tests share one definition.
 *
 * Responses are parsed with zod's default object mode, which strips unknown keys: a field rmx-server adds by
 * mistake (a hidden value, a bot's state) never reaches a client until it is added here on purpose
 * (spec "Anti-goals"). Prices, cash and quantities are decimal strings; timestamps are epoch milliseconds or
 * ISO strings, whichever rmx-server emits; ids are decimal strings (engine ids are u64, past JSON's 2^53).
 */
import { z } from 'zod';

const decimal = z.string().regex(/^-?\d+(\.\d+)?$/, 'Expected a decimal string');
const positiveDecimal = z.string().regex(/^\d+(\.\d+)?$/, 'Expected a positive decimal string');
const ts = z.union([z.number().int(), z.string()]);
/** Engine ids arrive as strings or (small) numbers; both leave the edge as strings. */
const id = z.union([z.string().regex(/^\d+$/), z.number().int().nonnegative()]).transform(String);
const seq = z.union([z.number().int(), z.string().regex(/^\d+$/)]);
const ratio = z.union([z.number(), decimal]);

export const SYMBOL_RE = /^[A-Z0-9]{1,8}$/;
export const symbolSchema = z.string().regex(SYMBOL_RE, 'Unknown symbol format');
const side = z.enum(['buy', 'sell']);
const intParam = (min: number, max: number) => z.coerce.number().int().min(min).max(max);
const idParam = z.string().regex(/^\d{1,20}$/, 'Expected a numeric id');
const timeParam = z.string().regex(/^(\d{1,15}|\d{4}-\d{2}-\d{2}T[\d:.]+Z?)$/, 'Expected epoch ms or an ISO time');

/** 1s, 5s and 15s are kept in the engine's memory only: the last 2 h, 6 h and 12 h respectively. */
export const CANDLE_INTERVALS = ['1s', '5s', '15s', '1m', '5m', '15m', '1h', '1d'] as const;

// ─── Requests ────────────────────────────────────────────────────────────

export const symbolPath = z.object({ sym: symbolSchema });
export const orderIdPath = z.object({ id: idParam });
export const bookQuery = z.object({ depth: intParam(1, 100).optional() });
export const tradesQuery = z.object({ limit: intParam(1, 1000).optional(), before: idParam.optional() });
export const candlesQuery = z.object({
  interval: z.enum(CANDLE_INTERVALS),
  from: timeParam.optional(),
  to: timeParam.optional(),
  limit: intParam(1, 1000).optional(),
});
export const newsQuery = z.object({
  symbol: symbolSchema.optional(),
  limit: intParam(1, 200).optional(),
  before: idParam.optional(),
});
export const ordersQuery = z.object({
  status: z.enum(['open', 'all']).optional(),
  symbol: symbolSchema.optional(),
  limit: intParam(1, 500).optional(),
});
export const cancelAllQuery = z.object({ symbol: symbolSchema.optional() });
export const fillsQuery = z.object({
  symbol: symbolSchema.optional(),
  limit: intParam(1, 500).optional(),
  before: idParam.optional(),
});
export const leaderboardQuery = z.object({ season: idParam.optional() });

/** `POST /orders`. Unknown keys (an `account`, a `userId`) are stripped, never forwarded. */
export const newOrderBody = z
  .object({
    symbol: symbolSchema,
    side,
    type: z.enum(['limit', 'market']),
    qty: positiveDecimal,
    price: positiveDecimal.optional(),
    tif: z.enum(['gtc', 'ioc', 'day']),
    postOnly: z.boolean().optional(),
    clientOrderId: z.string().min(1).max(64).regex(/^[\w.:-]+$/).optional(),
  })
  .refine((o) => (o.type === 'limit') === (o.price !== undefined), {
    message: 'A limit order needs a price and a market order takes none.',
  })
  .refine((o) => !(o.type === 'market' && o.postOnly), { message: 'A market order cannot be post-only.' });
export type NewOrder = z.infer<typeof newOrderBody>;

// ─── Responses ───────────────────────────────────────────────────────────

export const market = z.object({
  symbol: z.string(),
  name: z.string(),
  kind: z.enum(['stock', 'crypto']),
  sector: z.string(),
  tickSize: decimal,
  qtyDecimals: z.number().int().min(0).max(8),
  status: z.enum(['open', 'closed']),
  nextChange: ts.nullable(),
});
export const marketsResponse = z.array(market);

export const tickerResponse = z.object({
  symbol: z.string(),
  last: decimal.nullable(),
  bid: decimal.nullable(),
  ask: decimal.nullable(),
  bidSize: decimal.nullable(),
  askSize: decimal.nullable(),
  sessionOpen: z.boolean(),
  high: decimal.nullable(),
  low: decimal.nullable(),
  volume: decimal,
  change: decimal.nullable(),
  changePct: decimal.nullable(),
  ts,
});

const level = z.tuple([decimal, decimal]);
export const bookResponse = z.object({ seq, ts, bids: z.array(level), asks: z.array(level) });

export const tradesResponse = z.array(
  z.object({ id, px: decimal, qty: decimal, aggressor: side, ts }),
);

export const candlesResponse = z.array(
  z.object({ t: ts, o: decimal, h: decimal, l: decimal, c: decimal, v: decimal }),
);

export const newsResponse = z.array(
  z.object({ id, ts, symbols: z.array(z.string()), headline: z.string() }),
);

export const seasonResponse = z.object({ id, startsAt: ts, endsAt: ts });

export const accountResponse = z.object({
  cash: decimal,
  reserved: decimal,
  equity: decimal,
  positions: z.array(
    z.object({
      symbol: z.string(),
      qty: decimal,
      avgPx: decimal,
      last: decimal.nullable(),
      unrealizedPnl: decimal,
      // Shorting fields: optional, so an exchange from before shorting still parses.
      side: z.enum(['long', 'short']).optional(),
      realizedPnl: decimal.optional(),
      locked: decimal.optional(),
      buyInPx: decimal.nullable().optional(),
    }),
  ),
  season: seasonResponse,
  /** 0-3, from the member's notional volume over the last 30 days (spec "Units", fees). */
  feeTier: z.number().int().min(0).max(3),
  volume30d: decimal,
  /** The 30-day volume that reaches the next tier; null at Tier 3. */
  nextTierAt: decimal.nullable(),
  /** Margin (spec "Shorting and margin"): collateral locked for shorts, free cash, the shorts' value, and the
   * equity they need (30% of their value) before a buy-in. */
  marginUsed: decimal.optional(),
  available: decimal.optional(),
  shortValue: decimal.optional(),
  maintenance: decimal.optional(),
  marginStatus: z.enum(['none', 'ok', 'warning', 'buy_in']).optional(),
  realizedPnl: decimal.optional(),
  borrowFees: decimal.optional(),
  /** Daily borrow fee on a short's value, percent. */
  borrowRatePct: decimal.optional(),
  lastBuyIn: z.object({ symbol: z.string(), qty: decimal, mark: decimal, ts }).nullable().optional(),
});

export const order = z.object({
  id,
  clientOrderId: z.string().nullable().optional(),
  symbol: z.string(),
  side,
  type: z.enum(['limit', 'market']),
  price: decimal.nullable().optional(),
  qty: decimal,
  filledQty: decimal.optional(),
  tif: z.enum(['gtc', 'ioc', 'day']),
  postOnly: z.boolean().optional(),
  status: z.enum(['open', 'filled', 'cancelled', 'expired', 'rejected']),
  createdAt: ts.optional(),
  updatedAt: ts.optional(),
});
export const ordersResponse = z.array(order);
export const cancelAllResponse = z.object({ cancelled: z.number().int().nonnegative() });

export const fillsResponse = z.array(
  z.object({
    id,
    orderId: id,
    symbol: z.string(),
    side,
    px: decimal,
    qty: decimal,
    fee: decimal,
    liquidity: z.enum(['maker', 'taker']),
    ts,
  }),
);

/** What rmx-server answers; the edge swaps `userId` for `name` and `handle` (spec: "TS joins display names"). */
export const leaderboardUpstream = z.array(
  z.object({ rank: z.number().int().positive(), userId: z.string(), returnPct: ratio, equity: decimal }),
);
/** What the edge serves: the member's display name and handle, never their account id. */
export type LeaderboardRow = Omit<z.infer<typeof leaderboardUpstream>[number], 'userId'> & {
  name: string | null;
  handle: string | null;
};

/**
 * `GET /v1/firms`: market-making firms' public stats, published 15 minutes late (`asOf`), never positions
 * (spec "Market-making firms"). Money as decimal strings; `marketSharePct` is the firm's share of season notional.
 */
export const firmsResponse = z.array(
  z.object({
    id: z.string(),
    name: z.string(),
    instruments: z.array(z.string()),
    equity: decimal,
    pnlDay: decimal,
    pnlSeason: decimal,
    volume: decimal,
    marketSharePct: decimal,
    avgSpreadBp: decimal,
    asOf: ts,
  }),
);

export const streamTokenResponse = z.object({ token: z.string(), exp: z.number().int() });

/** The error envelope rmx-server answers with (spec "Errors"). */
export const upstreamError = z.object({
  error: z.object({ code: z.string().regex(/^[a-z][a-z0-9_]{0,63}$/), message: z.string().max(500).optional() }),
});

/** Error codes rmx-server may answer with. */
export const EXCHANGE_ERROR_CODES = [
  'insufficient_funds',
  'insufficient_position',
  'insufficient_margin',
  'market_closed',
  'post_only_would_cross',
  'unknown_symbol',
  'invalid_qty',
  'invalid_price',
  'not_found',
  'rate_limited',
] as const;
