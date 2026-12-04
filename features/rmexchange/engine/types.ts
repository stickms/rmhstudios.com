/**
 * RMexcHange wire shapes, as the UI receives them (spec "Internal HTTP API" and "WebSocket",
 * docs/superpowers/specs/2026-12-03-rmexchange-design.md). They mirror the edge's zod contracts
 * (`lib/exchange/contracts.ts` on the R1-edge branch) field for field: prices, cash and quantities are
 * decimal strings, ids are decimal strings, timestamps are epoch milliseconds. Nothing here is computed
 * by the UI from hidden state; a source may only produce these shapes.
 */

export type Side = 'buy' | 'sell';
export type OrderKind = 'limit' | 'market';
export type TimeInForce = 'gtc' | 'ioc' | 'day';
export type InstrumentKind = 'stock' | 'crypto';
export type CandleInterval = '1s' | '5s' | '15s' | '1m' | '5m' | '15m' | '1h' | '1d';
export const CANDLE_INTERVALS: readonly CandleInterval[] = ['1s', '5s', '15s', '1m', '5m', '15m', '1h', '1d'];
/** Sub-minute intervals: the server keeps only the last 2 h / 6 h / 12 h of them. */
export const SHORT_HISTORY_INTERVALS: readonly CandleInterval[] = ['1s', '5s', '15s'];
/** Tick-count candles: N trades to a bar, built by the client (`tick-bars.ts`). */
export type TickInterval = '10T' | '100T' | '1000T';
export const TICK_INTERVALS: readonly TickInterval[] = ['10T', '100T', '1000T'];
/** What the chart shows: candles of an interval, tick-count candles, or `tick`, a line of every trade. */
export type ChartInterval = 'tick' | TickInterval | CandleInterval;
export const CHART_INTERVALS: readonly ChartInterval[] = ['tick', ...TICK_INTERVALS, ...CANDLE_INTERVALS];

/** A decimal string such as "182.44" or "0.2500". */
export type Dec = string;

export interface Market {
  symbol: string;
  name: string;
  kind: InstrumentKind;
  sector: string;
  tickSize: Dec;
  qtyDecimals: number;
  status: 'open' | 'closed';
  /** When `status` next flips (epoch ms); null for 24/7 crypto. */
  nextChange: number | null;
}

export interface Ticker {
  symbol: string;
  last: Dec | null;
  bid: Dec | null;
  ask: Dec | null;
  bidSize: Dec | null;
  askSize: Dec | null;
  sessionOpen: boolean;
  high: Dec | null;
  low: Dec | null;
  volume: Dec;
  change: Dec | null;
  changePct: Dec | null;
  ts: number;
}

export type Level = [px: Dec, qty: Dec];

export interface BookSnapshot {
  seq: number;
  ts: number;
  bids: Level[];
  asks: Level[];
}

/** A `book:<SYM>` update: the levels that changed; a qty of "0" removes the level. */
export interface BookDelta {
  bids: Level[];
  asks: Level[];
}

export interface Trade {
  id: string;
  px: Dec;
  qty: Dec;
  aggressor: Side;
  ts: number;
}

export interface Candle {
  t: number;
  o: Dec;
  h: Dec;
  l: Dec;
  c: Dec;
  v: Dec;
}

export interface NewsItem {
  id: string;
  ts: number;
  symbols: string[];
  headline: string;
}

export interface Season {
  id: string;
  startsAt: number;
  endsAt: number;
}

export interface Position {
  symbol: string;
  /** Negative for a short. */
  qty: Dec;
  side?: 'long' | 'short';
  avgPx: Dec;
  last: Dec | null;
  unrealizedPnl: Dec;
  /** Season realized P&L on this symbol, before fees. */
  realizedPnl?: Dec;
  /** A short's cash collateral: its proceeds plus the extra 50% initial margin. */
  locked?: Dec;
  /** A short's estimated buy-in price (others held still); null for longs. */
  buyInPx?: Dec | null;
}

/** `none` without shorts; `warning` when equity is under 1.5x maintenance; `buy_in` below maintenance. */
export type MarginStatus = 'none' | 'ok' | 'warning' | 'buy_in';

export interface BuyInNotice {
  symbol: string;
  qty: Dec;
  mark: Dec;
  ts: number;
}

export interface Account {
  cash: Dec;
  reserved: Dec;
  equity: Dec;
  positions: Position[];
  season: Season;
  /** 0 to 3, from the 30-day notional volume. */
  feeTier: number;
  volume30d: Dec;
  /** The 30-day volume that reaches the next tier; null at Tier 3. */
  nextTierAt: Dec | null;
  /** Cash locked as short collateral. The margin fields are absent from an exchange without shorting. */
  marginUsed?: Dec;
  /** Free cash: cash less `reserved` and `marginUsed`. */
  available?: Dec;
  /** Market value of all shorts. */
  shortValue?: Dec;
  /** Equity the shorts need (30% of `shortValue`); below it, they are bought in. */
  maintenance?: Dec;
  marginStatus?: MarginStatus;
  realizedPnl?: Dec;
  /** Borrow fees paid this season. */
  borrowFees?: Dec;
  /** Daily borrow fee on a short's value, percent. */
  borrowRatePct?: Dec;
  lastBuyIn?: BuyInNotice | null;
}

export interface NewOrderRequest {
  symbol: string;
  side: Side;
  type: OrderKind;
  qty: Dec;
  price?: Dec;
  tif: TimeInForce;
  postOnly?: boolean;
  clientOrderId?: string;
}

export type OrderStatus = 'open' | 'filled' | 'cancelled' | 'expired' | 'rejected';

export interface Order {
  id: string;
  clientOrderId?: string | null;
  symbol: string;
  side: Side;
  type: OrderKind;
  price?: Dec | null;
  qty: Dec;
  filledQty?: Dec;
  tif: TimeInForce;
  postOnly?: boolean;
  status: OrderStatus;
  createdAt?: number;
  updatedAt?: number;
}

export interface Fill {
  id: string;
  orderId: string;
  symbol: string;
  side: Side;
  px: Dec;
  qty: Dec;
  fee: Dec;
  liquidity: 'maker' | 'taker';
  ts: number;
}

/** A ranked member as the edge serves it: display name and handle, never the account id. */
export interface LeaderboardRow {
  rank: number;
  returnPct: Dec;
  equity: Dec;
  name: string | null;
  handle: string | null;
}

/** `GET /v1/firms`: public, delayed firm stats (spec "Market-making firms"); positions are never published. */
export interface Firm {
  id: string;
  name: string;
  /** Symbols the firm quotes. */
  instruments: string[];
  equity: Dec;
  pnlDay: Dec;
  pnlSeason: Dec;
  volume: Dec;
  /** Share of traded volume, percent. */
  marketSharePct: Dec;
  /** Average quoted spread, basis points. */
  avgSpreadBp: Dec;
  /** The moment these stats describe (15 minutes behind in session). */
  asOf: number;
}

export type ExchangeErrorCode =
  | 'insufficient_funds'
  | 'insufficient_position'
  | 'insufficient_margin'
  | 'market_closed'
  | 'post_only_would_cross'
  | 'unknown_symbol'
  | 'invalid_qty'
  | 'invalid_price'
  | 'not_found'
  | 'rate_limited'
  | 'exchange_unavailable';

export class ExchangeError extends Error {
  constructor(
    readonly code: ExchangeErrorCode,
    message?: string,
  ) {
    super(message ?? code);
  }
}

/** One server message on `/exchange-ws/v1/stream`: `{ch, type, seq, data}`. */
export interface StreamMessage<T = unknown> {
  ch: string;
  type: 'snapshot' | 'update';
  seq: number;
  data: T;
}
