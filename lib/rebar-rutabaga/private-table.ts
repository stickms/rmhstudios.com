/**
 * Private dining, the maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Private dining"): the numbers the banquet page adds beside the table drawn from above. Everything is worked out
 * from the existing facts (`dining.ts`, `prices.ts`, `menu.ts`) so a new line can never contradict an old one.
 *
 *   - `PRIVATE`, `PRIVATE_PAIRS`: the page's palette (cherry, peacock blue, saffron, rose, forest green, with a wine
 *     ink, a cream and a deep peacock ground, and lime, tangerine, turquoise, violet and magenta clashing with them). `rr-private.css` writes the same hexes on `.rp-p-private`; every pair
 *     here is a text colour on the flat field it sits on, held to 4.5:1 by `private.max.test.tsx`.
 *   - `menuCard(n)`: the card printed for a party of `n` (house facts: two carry from the pass, two plates a hand).
 *   - `seatingPlan(mode, n)`: how `placesFor` lays the table, as words can say it.
 *   - `depositShare()`: how much of a guest's price the deposit is.
 *
 * Pure and deterministic.
 */
import { COURSES } from './menu';
import { DEPOSIT_SEK, HALL_SEATS, placesFor, shopCandles, type DiningMode } from './dining';
import { JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from './prices';

export const PRIVATE = {
  cherry: '#d2133a',
  peacock: '#0b6f8f',
  saffron: '#f6b10a',
  rose: '#ff9ebb',
  forest: '#17553a',
  ink: '#1d0612',
  cream: '#fff4df',
  deep: '#063d4f',
  wine: '#5c0b22',
  // the second pass's clashing five: lime, tangerine, turquoise and violet carry text; magenta is decoration only
  lime: '#b8e000',
  tangerine: '#ff6a13',
  turquoise: '#19c3b1',
  violet: '#4b1fa8',
  magenta: '#e0148c',
} as const;

/** [text, field] */
export const PRIVATE_PAIRS: readonly (readonly [string, string])[] = [
  [PRIVATE.ink, PRIVATE.saffron],
  [PRIVATE.ink, PRIVATE.rose],
  [PRIVATE.ink, PRIVATE.cream],
  [PRIVATE.cream, PRIVATE.cherry],
  [PRIVATE.cream, PRIVATE.peacock],
  [PRIVATE.cream, PRIVATE.forest],
  [PRIVATE.cream, PRIVATE.deep],
  [PRIVATE.cream, PRIVATE.wine],
  [PRIVATE.saffron, PRIVATE.deep],
  [PRIVATE.saffron, PRIVATE.wine],
  [PRIVATE.saffron, PRIVATE.forest],
  [PRIVATE.rose, PRIVATE.deep],
  [PRIVATE.rose, PRIVATE.wine],
  [PRIVATE.cherry, PRIVATE.cream],
  [PRIVATE.forest, PRIVATE.cream],
  [PRIVATE.peacock, PRIVATE.cream],
  [PRIVATE.wine, PRIVATE.saffron],
  [PRIVATE.wine, PRIVATE.rose],
  [PRIVATE.deep, PRIVATE.saffron],
  [PRIVATE.ink, PRIVATE.lime],
  [PRIVATE.ink, PRIVATE.tangerine],
  [PRIVATE.ink, PRIVATE.turquoise],
  [PRIVATE.cream, PRIVATE.violet],
  [PRIVATE.saffron, PRIVATE.violet],
];

/** Plates a carrier takes from the pass at once, and how many carry (house: "Pass and plates, 2" on the kitchen page). */
export const PLATES_A_HAND = 2;
export const CARRIERS = 2;
/** The cellar's pairing: eight pours for nine courses (the cellar page). */
export const POURS = 8;

export interface MenuCard {
  guests: number;
  courses: number;
  /** Plates the pass sends over the evening. */
  plates: number;
  /** Glasses poured with the wine or the juice pairing. */
  pours: number;
  /** Trips from the pass for each course to reach every place. */
  rounds: number;
  total: number;
  withWine: number;
  withJuice: number;
}

export function menuCard(n: number): MenuCard {
  return {
    guests: n,
    courses: COURSES.length,
    plates: n * COURSES.length,
    pours: n * POURS,
    rounds: Math.ceil(n / (PLATES_A_HAND * CARRIERS)),
    total: n * MENU_PRICE_SEK,
    withWine: n * (MENU_PRICE_SEK + WINE_PAIRING_SEK),
    withJuice: n * (MENU_PRICE_SEK + JUICE_PAIRING_SEK),
  };
}

export type SeatingPlan =
  | { mode: 'patterns'; north: number; south: number; candles: number }
  | { mode: 'hall'; tables: number; perTable: number[]; spare: number };

/** The seating as `placesFor` lays it: two sides of the long table, or the hall's tables in use and their places. */
export function seatingPlan(mode: DiningMode, n: number): SeatingPlan {
  const places = placesFor(mode, n);
  if (mode === 'patterns') {
    const north = places.filter((p) => p.side === -1).length;
    return { mode, north, south: places.length - north, candles: shopCandles(n) };
  }
  const seats = HALL_SEATS.reduce((a, b) => a + b, 0);
  // placesFor hands the guests round the six tables one at a time, so table i gets every sixth guest until it is full.
  const perTable = HALL_SEATS.map(() => 0);
  const seated = HALL_SEATS.map(() => 0);
  for (let i = 0; i < n; i++) {
    let t = i % HALL_SEATS.length;
    for (let tries = 0; tries < HALL_SEATS.length && seated[t]! >= HALL_SEATS[t]!; tries++) t = (t + 1) % HALL_SEATS.length;
    seated[t] = seated[t]! + 1;
    perTable[t] = perTable[t]! + 1;
  }
  return { mode, tables: perTable.filter((k) => k > 0).length, perTable, spare: seats - n };
}

/** The deposit as a whole per cent of one guest's price. */
export const depositShare = (): number => Math.round((DEPOSIT_SEK / MENU_PRICE_SEK) * 100);

export const OCCASIONS = ['birthday', 'wedding', 'company', 'farewell'] as const;
export type Occasion = (typeof OCCASIONS)[number];
