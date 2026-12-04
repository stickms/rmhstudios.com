/**
 * Tick-count candles (TradingView's "10T", "100T", "1000T"): each bar is N consecutive trades, whatever the clock
 * says. The server has no such interval, so the client builds them from the trades it already has: a REST backfill
 * (`GET /markets/{sym}/trades`, paged with `before`) and then the live `trades:<SYM>` stream, on the same path.
 *
 * A bar's `t` is its first trade's time, so time-anchored drawings and the axis read clock time. Bars count from
 * the oldest backfilled trade, so the newest bar is the one still filling. Each trade is counted once: anything at
 * or below the newest trade id already folded in is dropped, which covers both the stream's overlap with the
 * backfill and a repeated message.
 */
import { TICK_INTERVALS, type Candle, type TickInterval, type Trade } from './types';

export const isTickInterval = (iv: string): iv is TickInterval => (TICK_INTERVALS as readonly string[]).includes(iv);

/** Trades per bar. */
export const ticksPerBar = (iv: TickInterval) => Number.parseInt(iv, 10);

/**
 * How deep the backfill goes: about 200 bars, at most 30 pages of the endpoint's 1,000-trade maximum. That is
 * 2 pages for 10T and 20 for 100T, but caps 1000T at 30 bars (30,000 trades).
 * shortcut: 1000T opens shallow; a server-side tick-bar endpoint (or a deeper trades page) would fix it.
 */
export const BACKFILL_PAGE = 1_000;
export const BACKFILL_MAX_PAGES = 30;
export const backfillTrades = (iv: TickInterval) => Math.min(ticksPerBar(iv) * 200, BACKFILL_PAGE * BACKFILL_MAX_PAGES);

/** Bars kept; past this the oldest are dropped down to {@link KEEP_AFTER_TRIM} (one redraw, not one per bar). */
const MAX_BARS = 2_000;
const KEEP_AFTER_TRIM = 1_500;

export interface TickBars {
  /** Oldest first; the last one may hold fewer than N trades. */
  bars: Candle[];
  /** Trades in the last bar. */
  inLast: number;
  /** The newest trade id folded in. */
  lastId: string | null;
}

export const EMPTY_TICK_BARS: TickBars = { bars: [], inLast: 0, lastId: null };

/** Trade ids are increasing integers as decimal strings (possibly past 2^53): compare by length, then digits. */
export function idAfter(a: string, b: string | null): boolean {
  if (b === null) return true;
  return a.length !== b.length ? a.length > b.length : a > b;
}

const addQty = (a: string, b: string) => String(+(Number(a) + Number(b)).toFixed(8));
const max = (a: string, b: string) => (Number(b) > Number(a) ? b : a);
const min = (a: string, b: string) => (Number(b) < Number(a) ? b : a);

/**
 * Folds trades (oldest first) into the bars, N trades to a bar. Returns `prev` itself when nothing new arrived,
 * so a store subscriber sees no change.
 */
export function foldTrades(prev: TickBars, trades: readonly Trade[], n: number): TickBars {
  let { inLast, lastId } = prev;
  let bars: Candle[] | null = null;
  for (const tr of trades) {
    if (!idAfter(tr.id, lastId)) continue;
    bars ??= [...prev.bars];
    const last = bars[bars.length - 1];
    if (!last || inLast >= n) {
      bars.push({ t: tr.ts, o: tr.px, h: tr.px, l: tr.px, c: tr.px, v: tr.qty });
      inLast = 1;
    } else {
      bars[bars.length - 1] = { t: last.t, o: last.o, h: max(last.h, tr.px), l: min(last.l, tr.px), c: tr.px, v: addQty(last.v, tr.qty) };
      inLast++;
    }
    lastId = tr.id;
  }
  if (!bars) return prev;
  if (bars.length > MAX_BARS) bars = bars.slice(-KEEP_AFTER_TRIM);
  return { bars, inLast, lastId };
}

/**
 * The backfill: pages back from the newest trade until `want` trades or the history runs out, then folds them
 * oldest first. `page(before)` is the trades endpoint, newest first.
 */
export async function loadTickHistory(
  page: (before: string | undefined) => Promise<Trade[]>,
  want: number,
): Promise<Trade[]> {
  const pages: Trade[][] = [];
  let got = 0;
  let before: string | undefined;
  while (got < want) {
    const rows = await page(before);
    if (rows.length === 0) break;
    pages.push(rows);
    got += rows.length;
    before = rows[rows.length - 1].id;
    if (rows.length < BACKFILL_PAGE) break;
  }
  return pages.flat().reverse();
}
