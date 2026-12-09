/**
 * Rebar & Rutabaga: private dining as numbers and positions. Two ways to have a room: the pattern shop (6 to 10 guests,
 * one 5.4 m steel table, any service night) and the whole hall (14 to 22, six tables, Tuesdays from 19:00). The page
 * draws the table from above for whichever the guest picks and however many; this file says where every place goes.
 *
 * Coordinates are SVG units in a 720 x 380 drawing. The pattern shop is drawn at 118 units to the metre.
 */
import { MENU_PRICE_SEK } from './prices';

export type DiningMode = 'patterns' | 'hall';

export const DINING: Readonly<Record<DiningMode, { min: number; max: number }>> = {
  patterns: { min: 6, max: 10 },
  hall: { min: 14, max: 22 },
};

/** Deposit per guest, kronor, as the four steps say. */
export const DEPOSIT_SEK = 500;
/** The hall's six tables seat 4 + 4 + 3 + 4 + 4 + 3. */
export const HALL_SEATS = [4, 4, 3, 4, 4, 3] as const;

export const SVG_W = 720;
export const SVG_H = 380;
export const UNITS_PER_M = 118;
/** The pattern-shop table: 5.4 m by 1.0 m, centred. */
export const SHOP_TABLE = { x: (SVG_W - 5.4 * UNITS_PER_M) / 2, y: (SVG_H - UNITS_PER_M) / 2, w: 5.4 * UNITS_PER_M, h: UNITS_PER_M };
/** The hall's tables, drawn at 50 units to the metre. */
export const HALL_TABLES = [0, 1, 2, 3, 4, 5].map((i) => ({ x: 62 + (i % 3) * 225, y: 104 + Math.floor(i / 3) * 140, w: 150, h: 48 }));

export const clampGuests = (mode: DiningMode, n: number): number => Math.min(DINING[mode].max, Math.max(DINING[mode].min, Math.round(n)));
export const totalSek = (n: number): number => n * MENU_PRICE_SEK;
export const depositSek = (n: number): number => n * DEPOSIT_SEK;
/** Candles on the pattern-shop table: one between every two guests. */
export const shopCandles = (n: number): number => Math.ceil(n / 2);

export interface Place {
  x: number;
  y: number;
  /** Which way the knife and fork point: -1 for the north side, 1 for the south. */
  side: -1 | 1;
}

const r1 = (v: number) => Math.round(v * 10) / 10;

/** Where each of `n` places goes. Every index keeps its own place across modes, so the page can move them. */
export function placesFor(mode: DiningMode, n: number): Place[] {
  const out: Place[] = [];
  if (mode === 'patterns') {
    const top = Math.ceil(n / 2);
    const bottom = n - top;
    const t = SHOP_TABLE;
    for (let i = 0; i < n; i++) {
      const row = i % 2 === 0 ? 0 : 1;
      const k = Math.floor(i / 2);
      const count = row === 0 ? top : bottom;
      out.push({ x: r1(t.x + (t.w * (k + 0.5)) / count), y: r1(row === 0 ? t.y + 26 : t.y + t.h - 26), side: row === 0 ? -1 : 1 });
    }
    return out;
  }
  // The hall: hand the guests round the tables one at a time, up to each table's seats.
  const seated: number[] = HALL_SEATS.map(() => 0);
  const order: number[] = [];
  for (let i = 0; i < n; i++) {
    let t = i % 6;
    for (let tries = 0; tries < 6 && seated[t]! >= HALL_SEATS[t]!; tries++) t = (t + 1) % 6;
    seated[t] = seated[t]! + 1;
    order.push(t);
  }
  const used: number[] = HALL_SEATS.map(() => 0);
  for (const ti of order) {
    const tb = HALL_TABLES[ti]!;
    const k = used[ti]!;
    used[ti] = k + 1;
    const col = k % 2;
    const north = k < 2;
    const x = tb.x + tb.w * (col === 0 ? 0.28 : 0.72);
    out.push({ x: r1(x), y: r1(north ? tb.y - 20 : tb.y + tb.h + 20), side: north ? -1 : 1 });
  }
  return out;
}

/** The candles: along the centre of the pattern-shop table, or one on each of the hall's six tables. */
export function candlesFor(mode: DiningMode, n: number): { x: number; y: number }[] {
  if (mode === 'patterns') {
    const c = shopCandles(n);
    return Array.from({ length: c }, (_, j) => ({ x: r1(SHOP_TABLE.x + (SHOP_TABLE.w * (j + 0.5)) / c), y: r1(SHOP_TABLE.y + SHOP_TABLE.h / 2) }));
  }
  return HALL_TABLES.map((t) => ({ x: t.x + t.w / 2, y: t.y + t.h / 2 }));
}
