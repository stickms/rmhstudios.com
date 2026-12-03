/**
 * Decimal strings <-> integer units. The exchange speaks decimal strings ("182.44", "0.2500"); the UI
 * validates and sums them as integers (cents for prices and cash, 10^-qtyDecimals for quantities), never
 * as floats, so a ticket can say exactly whether a price sits on the tick.
 */
import type { Dec } from './types';

/** Price decimals: prices and cash are whole cents (spec "Units"). */
export const PRICE_DECIMALS = 2;

const DEC_RE = /^(-)?(\d+)(?:\.(\d+))?$/;

/** Parse a decimal string into integer units of 10^-decimals. Null when malformed or too precise. */
export function toUnits(s: string, decimals: number): number | null {
  const m = DEC_RE.exec(s.trim());
  if (!m) return null;
  const frac = m[3] ?? '';
  if (frac.length > decimals && /[1-9]/.test(frac.slice(decimals))) return null;
  const digits = m[2] + frac.slice(0, decimals).padEnd(decimals, '0');
  const n = Number(digits);
  if (!Number.isSafeInteger(n)) return null;
  return m[1] && n !== 0 ? -n : n;
}

/** Integer units back to a decimal string with exactly `decimals` places. */
export function fromUnits(n: number, decimals: number): Dec {
  const neg = n < 0;
  const s = String(Math.abs(Math.trunc(n))).padStart(decimals + 1, '0');
  const body = decimals ? `${s.slice(0, -decimals)}.${s.slice(-decimals)}` : s;
  return neg ? `-${body}` : body;
}

/**
 * Display a decimal string with thousands separators and exactly `decimals` places, without passing
 * through a float. `signed` prefixes "+" on positives (for change and P&L columns).
 */
export function formatDec(s: Dec | null | undefined, decimals: number, opts: { signed?: boolean } = {}): string {
  if (s == null) return '–';
  const n = toUnitsRounded(s, decimals);
  if (n === null) return '–';
  const plain = fromUnits(Math.abs(n), decimals);
  const [int, frac] = plain.split('.');
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const sign = n < 0 ? '−' : opts.signed && n > 0 ? '+' : '';
  return `${sign}${grouped}${frac !== undefined ? `.${frac}` : ''}`;
}

/** Like toUnits, but rounds half away from zero instead of refusing extra places (display only). */
export function toUnitsRounded(s: string, decimals: number): number | null {
  const m = DEC_RE.exec(s.trim());
  if (!m) return null;
  const frac = m[3] ?? '';
  const kept = Number(m[2] + frac.slice(0, decimals).padEnd(decimals, '0'));
  const up = frac.length > decimals && Number(frac[decimals]) >= 5 ? 1 : 0;
  const n = kept + up;
  return m[1] && n !== 0 ? -n : n;
}

/** Compact volume: 1.2M, 34.5K. Display only. */
export function formatCompact(s: Dec | null | undefined): string {
  if (s == null) return '–';
  const n = Number(s);
  if (!Number.isFinite(n)) return '–';
  const abs = Math.abs(n);
  if (abs >= 1e9) return `${(n / 1e9).toFixed(1)}B`;
  if (abs >= 1e6) return `${(n / 1e6).toFixed(1)}M`;
  if (abs >= 1e3) return `${(n / 1e3).toFixed(1)}K`;
  return String(Math.round(n));
}

export type PriceCheck = { ok: true; units: number } | { ok: false; code: 'invalid_price' };
export type QtyCheck = { ok: true; units: number } | { ok: false; code: 'invalid_qty' };

/** A limit price is valid when it is positive, has at most cent precision and sits on the tick. */
export function checkPrice(price: string, tickSize: Dec): PriceCheck {
  const units = toUnits(price, PRICE_DECIMALS);
  const tick = toUnits(tickSize, PRICE_DECIMALS);
  if (units === null || tick === null || tick <= 0 || units <= 0 || units % tick !== 0) {
    return { ok: false, code: 'invalid_price' };
  }
  return { ok: true, units };
}

/** A quantity is valid when it is positive and has no more places than the instrument's qtyDecimals. */
export function checkQty(qty: string, qtyDecimals: number): QtyCheck {
  const units = toUnits(qty, qtyDecimals);
  if (units === null || units <= 0) return { ok: false, code: 'invalid_qty' };
  return { ok: true, units };
}
