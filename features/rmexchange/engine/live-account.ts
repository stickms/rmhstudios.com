/**
 * The member's account at live prices. rmx-server pushes `account` only when the account itself changes (a fill,
 * an order's reserve, a buy-in), never when a price moves, so the snapshot's marks go stale between the member's
 * own trades. These recompute every mark-dependent number from the snapshot's cash and positions and the live
 * tickers (which arrive once per frame, `frame-batch.ts`), with the server's own formulas
 * (`exchange/crates/rmx-server/src/core.rs`):
 *
 *  - equity and a position's P&L: marked at the last trade, a never-traded holding at its average price;
 *  - shorts' value, maintenance, margin status and the buy-in price: at the risk mark. The engine's risk mark is the
 *    mid clamped to a band around the recent tape's VWAP, which the client does not have; here it is the mid (the
 *    last trade without a two-sided book). The two differ only when the band binds, and the next snapshot corrects it.
 *
 * Until a ticker has arrived for one of the account's symbols there is nothing fresher than the snapshot, so its own
 * figures show unchanged.
 *
 * Each selector returns a string (or a primitive), so a subscriber re-renders only when its own figure changes.
 * Integer cents and quantity units throughout, truncating toward zero like the server's i128 division.
 */
import { PRICE_DECIMALS, fromUnits, toUnits } from './decimal';
import { MAINTENANCE_PCT } from './margin';
import type { ExchangeState } from './store';
import type { Account, Dec, MarginStatus, Position, Ticker } from './types';

type Tickers = Record<string, Ticker>;

const cents = (d: Dec | null | undefined): number | null => (d == null ? null : toUnits(d, PRICE_DECIMALS));
const money = (n: number): Dec => fromUnits(n, PRICE_DECIMALS);
/** A position's quantity in whole units of its own last decimal (the math below divides the same scale back out). */
const qtyDecimals = (p: Position) => p.qty.split('.')[1]?.length ?? 0;
const scaleOf = (p: Position) => 10 ** qtyDecimals(p);
const unitsOf = (p: Position) => toUnits(p.qty, qtyDecimals(p)) ?? 0;

/** The last trade's price (cents): the live ticker's, else the snapshot's. */
function lastCents(p: Position, tickers: Tickers): number | null {
  return cents(tickers[p.symbol]?.last) ?? cents(p.last);
}

/** The risk mark (cents): the live mid, else the last trade. */
function riskCents(p: Position, tickers: Tickers): number | null {
  const tk = tickers[p.symbol];
  const bid = cents(tk?.bid);
  const ask = cents(tk?.ask);
  if (bid !== null && ask !== null) return Math.trunc((bid + ask) / 2);
  return lastCents(p, tickers);
}

/** Whether any of the account's symbols has a live ticker (else the snapshot's figures are the freshest). */
const live = (account: Account, tickers: Tickers) => account.positions.some((p) => tickers[p.symbol]);

/** A position's last price, live. */
export function positionLast(p: Position, tickers: Tickers): Dec | null {
  const c = lastCents(p, tickers);
  return c === null ? null : money(c);
}

/** A position's unrealized P&L at the last trade: (last - avg) x qty; zero before the symbol has traded. */
export function positionPnl(p: Position, tickers: Tickers): Dec {
  if (!tickers[p.symbol]) return p.unrealizedPnl;
  const last = lastCents(p, tickers);
  const avg = cents(p.avgPx) ?? 0;
  if (last === null) return p.unrealizedPnl;
  return money(Math.trunc(((last - avg) * unitsOf(p)) / scaleOf(p)));
}

/** Unrealized P&L as a percent of the position's cost (signed for a short's gain too), two decimals. */
export function positionPnlPct(p: Position, tickers: Tickers): Dec | null {
  const avg = cents(p.avgPx) ?? 0;
  const last = lastCents(p, tickers);
  if (!avg || last === null) return null;
  const pct = ((last - avg) / avg) * 100 * Math.sign(unitsOf(p));
  return pct.toFixed(2);
}

/** A position's market value at the last trade (negative for a short). */
export function positionValue(p: Position, tickers: Tickers): Dec {
  const px = lastCents(p, tickers) ?? cents(p.avgPx) ?? 0;
  return money(Math.trunc((px * unitsOf(p)) / scaleOf(p)));
}

/** Equity: cash plus every position at its last trade (a never-traded one at its average price). */
export function liveEquity(account: Account, tickers: Tickers): Dec {
  if (!live(account, tickers)) return account.equity;
  let eq = cents(account.cash) ?? 0;
  for (const p of account.positions) {
    const px = lastCents(p, tickers) ?? cents(p.avgPx) ?? 0;
    eq += Math.trunc((px * unitsOf(p)) / scaleOf(p));
  }
  return money(eq);
}

interface Risk {
  /** Equity at the risk marks (cents). */
  equity: number;
  shortValue: number;
  maintenance: number;
  status: MarginStatus;
}

/** The engine's `margin()`: equity, the shorts' value and the maintenance they need, at the risk marks. */
function risk(account: Account, tickers: Tickers): Risk {
  let equity = cents(account.cash) ?? 0;
  let shortValue = 0;
  for (const p of account.positions) {
    const m = riskCents(p, tickers);
    if (m === null) continue;
    const v = m * unitsOf(p);
    const s = scaleOf(p);
    if (v > 0) equity += Math.trunc(v / s);
    else if (v < 0) {
      const sv = Math.ceil(-v / s);
      equity -= sv;
      shortValue += sv;
    }
  }
  const maintenance = Math.ceil((shortValue * MAINTENANCE_PCT) / 100);
  const status: MarginStatus =
    shortValue === 0 ? 'none' : equity < maintenance ? 'buy_in' : equity * 2 < maintenance * 3 ? 'warning' : 'ok';
  return { equity, shortValue, maintenance, status };
}

export const liveShortValue = (account: Account, tickers: Tickers): Dec | undefined =>
  live(account, tickers) ? money(risk(account, tickers).shortValue) : account.shortValue;
export const liveMaintenance = (account: Account, tickers: Tickers): Dec | undefined =>
  live(account, tickers) ? money(risk(account, tickers).maintenance) : account.maintenance;
export const liveMarginStatus = (account: Account, tickers: Tickers): MarginStatus | undefined =>
  live(account, tickers) ? risk(account, tickers).status : account.marginStatus;

/**
 * A short's estimated buy-in price, others held still: the server's rule, mark + (equity - maintenance) / (1.3 x qty).
 * Null for a long.
 */
export function positionBuyInPx(account: Account, p: Position, tickers: Tickers): Dec | null {
  const q = unitsOf(p);
  if (q >= 0) return null;
  const mark = riskCents(p, tickers);
  if (mark === null || !live(account, tickers)) return p.buyInPx ?? null;
  const r = risk(account, tickers);
  const room = (r.equity - r.maintenance) * scaleOf(p) * 100;
  const perUnit = (100 + MAINTENANCE_PCT) * -q;
  return money(Math.max(0, mark + Math.floor(room / perUnit)));
}

// Store selectors: one figure each, a string or a primitive, so `useExchange` re-renders only on a change.

const position = (s: ExchangeState, symbol: string) => s.account?.positions.find((p) => p.symbol === symbol);

export const selectEquity = (s: ExchangeState): Dec | undefined => (s.account ? liveEquity(s.account, s.tickers) : undefined);
export const selectShortValue = (s: ExchangeState) => (s.account ? liveShortValue(s.account, s.tickers) : undefined);
export const selectMaintenance = (s: ExchangeState) => (s.account ? liveMaintenance(s.account, s.tickers) : undefined);
export const selectMarginStatus = (s: ExchangeState): MarginStatus | undefined =>
  s.account?.marginStatus === undefined ? undefined : liveMarginStatus(s.account, s.tickers);

export const selectPositionLast = (symbol: string) => (s: ExchangeState) => {
  const p = position(s, symbol);
  return p ? positionLast(p, s.tickers) : null;
};
export const selectPositionPnl = (symbol: string) => (s: ExchangeState) => {
  const p = position(s, symbol);
  return p ? positionPnl(p, s.tickers) : null;
};
export const selectPositionPnlPct = (symbol: string) => (s: ExchangeState) => {
  const p = position(s, symbol);
  return p ? positionPnlPct(p, s.tickers) : null;
};
export const selectPositionValue = (symbol: string) => (s: ExchangeState) => {
  const p = position(s, symbol);
  return p ? positionValue(p, s.tickers) : null;
};
export const selectPositionBuyIn = (symbol: string) => (s: ExchangeState) => {
  const p = position(s, symbol);
  return p && s.account ? positionBuyInPx(s.account, p, s.tickers) : null;
};
