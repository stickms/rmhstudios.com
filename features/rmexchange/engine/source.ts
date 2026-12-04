/**
 * Where the trading screen gets its data. One interface, two implementations: `HttpExchangeSource`
 * (`http-source.ts`, the real exchange over `/api/v1/exchange/*` and the stream) and the in-browser mock in
 * `mock-source.ts` (tests, and dev without rmx-server). `createExchangeSource()` is the one switch.
 *
 * Every method returns a spec shape from `types.ts` (REST), and `subscribe` delivers
 * `{ch, type, seq, data}` stream messages for the channels `ticker:<SYM>`, `book:<SYM>`, `trades:<SYM>`,
 * `candles:<SYM>:<interval>` (SYM may be the `RMH20` index), `news`, and the private `orders`, `fills`,
 * `account`.
 */
import { frameBatched } from './frame-batch';
import { HttpExchangeSource } from './http-source';
import { MockExchangeSource } from './mock-source';
import type {
  Account,
  BookSnapshot,
  Candle,
  CandleInterval,
  Fill,
  Firm,
  LeaderboardRow,
  Market,
  NewOrderRequest,
  NewsItem,
  Order,
  Season,
  StreamMessage,
  Ticker,
  Trade,
} from './types';

export type StreamHandler = (msg: StreamMessage) => void;

export interface ExchangeSource {
  markets(): Promise<Market[]>;
  ticker(symbol: string): Promise<Ticker>;
  book(symbol: string, depth?: number): Promise<BookSnapshot>;
  /** Newest first; `before` pages back (trades with a lower id). */
  trades(symbol: string, limit?: number, before?: string): Promise<Trade[]>;
  /** `GET /v1/markets/{sym}/candles`, or `/v1/index/RMH20/candles` for the index. */
  candles(symbol: string, interval: CandleInterval, limit?: number): Promise<Candle[]>;
  news(opts?: { symbol?: string; limit?: number }): Promise<NewsItem[]>;
  account(): Promise<Account>;
  orders(opts?: { status?: 'open' | 'all'; symbol?: string }): Promise<Order[]>;
  /** Throws `ExchangeError` with the spec's error codes. */
  placeOrder(order: NewOrderRequest): Promise<Order>;
  cancelOrder(id: string): Promise<void>;
  cancelAll(symbol?: string): Promise<{ cancelled: number }>;
  fills(opts?: { symbol?: string; limit?: number }): Promise<Fill[]>;
  leaderboard(): Promise<LeaderboardRow[]>;
  season(): Promise<Season>;
  firms(): Promise<Firm[]>;
  /** Subscribe to channels; returns the unsubscribe. A `book:` channel starts with a snapshot. */
  subscribe(channels: string[], onMessage: StreamHandler): () => void;
  /** Stream up (true) or down (false), for a source that can lose its connection. Returns the unsubscribe. */
  onConnection?(cb: (up: boolean) => void): () => void;
}

export { INDEX_SYMBOL } from './instruments';

/**
 * The real exchange, unless `VITE_RMEXCHANGE_SOURCE=mock` (dev without rmx-server running) or under Vitest,
 * where the mock keeps tests hermetic. Its stream is delivered once per frame (`frame-batch.ts`).
 */
export function createExchangeSource(): ExchangeSource {
  const mock = import.meta.env.VITE_RMEXCHANGE_SOURCE === 'mock' || import.meta.env.MODE === 'test';
  return frameBatched(mock ? new MockExchangeSource() : new HttpExchangeSource());
}
