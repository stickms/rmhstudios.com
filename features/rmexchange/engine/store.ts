/**
 * The trading screen's client store: one ExchangeSource, the channels the screen needs, and the state the
 * views read. Framework-free (zustand's vanilla store) so the stream handling is testable without React.
 */
import { createStore, type StoreApi } from 'zustand/vanilla';
import { BookFeed } from './book';
import { INDEX_SYMBOL } from './instruments';
import type { ExchangeSource } from './source';
import { savedInterval, saveInterval } from './saved-interval';
import {
  BACKFILL_PAGE,
  backfillTrades,
  EMPTY_TICK_BARS,
  foldTrades,
  isTickInterval,
  loadTickHistory,
  ticksPerBar,
  type TickBars,
} from './tick-bars';
import { ExchangeError } from './types';
import type {
  Account,
  Candle,
  ChartInterval,
  Fill,
  Level,
  Market,
  NewsItem,
  Order,
  StreamMessage,
  Ticker,
  Trade,
} from './types';

/** `offline`: the exchange answered 503 or its stream is down (it ships before the engine runs). */
export type ExchangeStatus = 'loading' | 'live' | 'offline';

export interface ExchangeState {
  status: ExchangeStatus;
  markets: Market[];
  tickers: Record<string, Ticker>;
  symbol: string;
  /** The chart's interval; `tick` charts `ticks` instead of candles. */
  interval: ChartInterval;
  /** Candles of the selected symbol and interval (empty in tick mode); for 10T/100T/1000T, built from trades. */
  candles: Candle[];
  /** Bumped on every candle message, so the chart can apply just the newest bar. */
  candleRev: number;
  book: { seq: number; bids: Level[]; asks: Level[] } | null;
  trades: Trade[];
  /** The selected symbol's recent trades, oldest first, for the tick chart. */
  ticks: Trade[];
  news: NewsItem[];
  account: Account | null;
  orders: Order[];
  fills: Fill[];
  /** RMH20's daily bar: open and last. */
  index: Candle | null;
  /** How many book resubscribes a seq gap has caused (shown nowhere; tests and debugging). */
  resubscribes: number;
  /**
   * Which lists have had their first snapshot. Until then a list is LOADING, not empty: the panels draw skeleton
   * rows instead of "No positions yet". `trades` resets with the symbol and `candles` with the symbol or interval; `account` is true once the account answered
   * or was refused (signed out), so a signed-out screen still reaches its empty states.
   */
  loaded: Record<LoadedList, boolean>;
}

export type LoadedList = 'trades' | 'candles' | 'news' | 'orders' | 'fills' | 'account';

const NOTHING_LOADED: Record<LoadedList, boolean> = {
  trades: false,
  candles: false,
  news: false,
  orders: false,
  fills: false,
  account: false,
};

const BOOK_DEPTH = 12;
/** How often an offline screen asks again. */
export const OFFLINE_RETRY_MS = 15_000;
const TRADES_KEPT = 80;
const TICKS_KEPT = 1_000;

export interface ExchangeStore {
  store: StoreApi<ExchangeState>;
  source: ExchangeSource;
  start(): Promise<void>;
  stop(): void;
  selectSymbol(symbol: string): void;
  setInterval(interval: ChartInterval): void;
}

export function createExchangeStore(source: ExchangeSource, initialSymbol = 'PEAR'): ExchangeStore {
  const store = createStore<ExchangeState>(() => ({
    status: 'loading',
    markets: [],
    tickers: {},
    symbol: initialSymbol,
    interval: savedInterval(),
    candles: [],
    candleRev: 0,
    book: null,
    trades: [],
    ticks: [],
    news: [],
    account: null,
    orders: [],
    fills: [],
    index: null,
    resubscribes: 0,
    loaded: NOTHING_LOADED,
  }));
  const set = store.setState;
  const get = store.getState;
  const markLoaded = (list: LoadedList, on = true) => {
    if (get().loaded[list] !== on) set({ loaded: { ...get().loaded, [list]: on } });
  };

  let global: (() => void) | null = null;
  let bookSub: (() => void) | null = null;
  let tradesSub: (() => void) | null = null;
  let candleSub: (() => void) | null = null;
  let feed: BookFeed | null = null;
  let connection: (() => void) | null = null;
  let retry: ReturnType<typeof setTimeout> | null = null;
  let stopped = false;
  /** Tick-count candles being built: trades per bar, and the live trades held while the backfill loads. */
  let tickBuild: { n: number; pending: Trade[] | null } | null = null;
  let tickBars: TickBars = EMPTY_TICK_BARS;

  /** Live trades (oldest first) into the tick-count candles, on the same path as the backfill. */
  const feedTickBars = (trades: Trade[]) => {
    if (!tickBuild) return;
    if (tickBuild.pending) {
      tickBuild.pending.push(...trades);
      return;
    }
    const next = foldTrades(tickBars, trades, tickBuild.n);
    if (next === tickBars) return;
    tickBars = next;
    set({ candles: next.bars, candleRev: get().candleRev + 1 });
  };

  const publishBook = () => {
    const b = feed?.book;
    set({ book: b ? { seq: b.seq, bids: b.levels('bids', BOOK_DEPTH), asks: b.levels('asks', BOOK_DEPTH) } : null });
  };

  const subscribeBook = (symbol: string) => {
    bookSub?.();
    const ch = `book:${symbol}`;
    const f = new BookFeed(() => {
      set({ resubscribes: get().resubscribes + 1 });
      // resubscribing yields a fresh snapshot; do it outside the handler that saw the gap
      queueMicrotask(() => {
        if (feed === f) subscribeBook(symbol);
      });
    });
    feed = f;
    bookSub = source.subscribe([ch], (msg) => {
      if (msg.ch !== ch || feed !== f) return;
      f.onMessage(msg);
      publishBook();
    });
  };

  const onGlobal = (msg: StreamMessage) => {
    const [kind, sym] = msg.ch.split(':');
    switch (kind) {
      case 'ticker': {
        const t = msg.data as Ticker;
        set({ tickers: { ...get().tickers, [t.symbol]: t } });
        break;
      }
      case 'news': {
        const items = msg.data as NewsItem[];
        set({ news: msg.type === 'snapshot' ? items : [...items, ...get().news].slice(0, 100) });
        if (msg.type === 'snapshot') markLoaded('news');
        break;
      }
      case 'orders': {
        const items = msg.data as Order[];
        if (msg.type === 'snapshot') {
          set({ orders: items });
          markLoaded('orders');
        } else {
          const byId = new Map(get().orders.map((o) => [o.id, o]));
          for (const o of items) {
            if (o.status === 'open') byId.set(o.id, o);
            else byId.delete(o.id);
          }
          set({ orders: [...byId.values()].sort((a, b) => (b.createdAt ?? 0) - (a.createdAt ?? 0)) });
        }
        break;
      }
      case 'fills': {
        const items = msg.data as Fill[];
        set({ fills: msg.type === 'snapshot' ? items : [...items, ...get().fills].slice(0, 200) });
        if (msg.type === 'snapshot') markLoaded('fills');
        break;
      }
      case 'account':
        // `null` is the source saying the account is not available (signed out): loaded, and nothing to show.
        set({ account: (msg.data as Account | null) ?? get().account });
        markLoaded('account');
        break;
      case 'candles':
        if (sym === INDEX_SYMBOL) {
          const d = msg.data as Candle | Candle[];
          set({ index: Array.isArray(d) ? (d[d.length - 1] ?? null) : d });
        }
        break;
    }
  };

  const subscribeSymbol = (symbol: string) => {
    subscribeBook(symbol);
    tradesSub?.();
    const ch = `trades:${symbol}`;
    set({ trades: [], ticks: [] });
    markLoaded('trades', false);
    tradesSub = source.subscribe([ch], (msg) => {
      if (msg.ch !== ch) return;
      // Newest first, as the stream and REST deliver them.
      const items = msg.data as Trade[];
      if (msg.type === 'snapshot') {
        set({ trades: items.slice(0, TRADES_KEPT), ticks: [...items].reverse().slice(-TICKS_KEPT) });
        markLoaded('trades');
        return;
      }
      feedTickBars([...items].reverse());
      const ticks = get().ticks;
      const lastTs = ticks[ticks.length - 1]?.ts ?? -Infinity;
      const fresh = [...items].reverse().filter((t) => t.ts >= lastTs);
      set({
        trades: [...items, ...get().trades].slice(0, TRADES_KEPT),
        ticks: fresh.length ? [...ticks, ...fresh].slice(-TICKS_KEPT) : ticks,
      });
    });
    subscribeCandles(symbol, get().interval);
  };

  const subscribeCandles = (symbol: string, interval: ChartInterval) => {
    candleSub?.();
    candleSub = null;
    tickBuild = null;
    tickBars = EMPTY_TICK_BARS;
    set({ candles: [] });
    markLoaded('candles', false);
    // The tick chart draws the trades channel, which is always subscribed.
    if (interval === 'tick') return;
    if (isTickInterval(interval)) {
      // Tick-count candles: the trade history, then live trades from the trades channel. Trades that arrive while
      // the history loads wait in `pending`; folding drops any the history already had (by id).
      const build = { n: ticksPerBar(interval), pending: [] as Trade[] | null };
      tickBuild = build;
      const done = (history: Trade[]) => {
        if (tickBuild !== build) return;
        tickBars = foldTrades(foldTrades(EMPTY_TICK_BARS, history, build.n), build.pending ?? [], build.n);
        build.pending = null;
        set({ candles: tickBars.bars, candleRev: get().candleRev + 1 });
        markLoaded('candles');
      };
      loadTickHistory((before) => source.trades(symbol, BACKFILL_PAGE, before), backfillTrades(interval)).then(
        done,
        (e) => {
          // No history (offline, or signed-out errors): the bars start from the live trades.
          if (!(e instanceof ExchangeError)) console.error('[rmexchange] trade history failed', e);
          done([]);
        },
      );
      return;
    }
    const ch = `candles:${symbol}:${interval}`;
    candleSub = source.subscribe([ch], (msg) => {
      if (msg.ch !== ch) return;
      if (msg.type === 'snapshot') {
        set({ candles: msg.data as Candle[], candleRev: get().candleRev + 1 });
        markLoaded('candles');
        return;
      }
      const bar = msg.data as Candle;
      const list = get().candles;
      const last = list[list.length - 1];
      const next = last && last.t === bar.t ? [...list.slice(0, -1), bar] : [...list, bar];
      set({ candles: next, candleRev: get().candleRev + 1 });
    });
  };

  return {
    store,
    source,
    async start() {
      stopped = false;
      let markets: Market[];
      try {
        markets = await source.markets();
      } catch (e) {
        if (stopped) return;
        if (!(e instanceof ExchangeError)) console.error('[rmexchange] markets failed', e);
        set({ status: 'offline' });
        retry = setTimeout(() => {
          retry = null;
          void this.start();
        }, OFFLINE_RETRY_MS);
        return;
      }
      if (stopped) return;
      set({ markets, status: 'live' });
      connection?.();
      connection = source.onConnection?.((up) => set({ status: up ? 'live' : 'offline' })) ?? null;
      global = source.subscribe(
        [
          ...markets.map((m) => `ticker:${m.symbol}`),
          `candles:${INDEX_SYMBOL}:1d`,
          'news',
          'orders',
          'fills',
          'account',
        ],
        onGlobal,
      );
      subscribeSymbol(get().symbol);
    },
    stop() {
      stopped = true;
      if (retry) clearTimeout(retry);
      retry = null;
      for (const u of [global, bookSub, tradesSub, candleSub, connection]) u?.();
      global = bookSub = tradesSub = candleSub = connection = null;
      feed = null;
      tickBuild = null;
    },
    selectSymbol(symbol) {
      if (symbol === get().symbol) return;
      set({ symbol, book: null });
      subscribeSymbol(symbol);
    },
    setInterval(interval) {
      if (interval === get().interval) return;
      set({ interval });
      saveInterval(interval);
      subscribeCandles(get().symbol, interval);
    },
  };
}
