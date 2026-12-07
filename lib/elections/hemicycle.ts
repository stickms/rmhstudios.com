/**
 * The parliament-chamber diagram: `total` seats laid out on concentric
 * half-rings, then dealt to the parties as wedges, Democrats from the left,
 * Republicans from the right, independents and seats not yet decided between.
 * That is how a hemicycle reads at a glance: the party that crosses the aisle
 * (the centre line) holds the chamber.
 *
 * Pure and client-safe; the overview's chamber scene draws it as SVG circles.
 */
import type { Party } from './types';

export interface Seat {
  /** Centre in a 200 x 104 viewBox; the chamber's centre is (100, 100). */
  x: number;
  y: number;
  /** Seat radius in the same units. */
  r: number;
  /** Angle from the left end of the floor, 0 (left) to PI (right). */
  a: number;
}

export const HEMI_VIEWBOX = '0 0 200 104';
const CX = 100;
const CY = 100;
const OUTER = 96;
const INNER_RATIO = 0.38;

/** Rows for a chamber of `total` seats: 5 for the Senate, 10 for the House, 11 for the Electoral College. */
export function hemicycleRows(total: number): number {
  return Math.max(2, Math.min(12, Math.round(Math.sqrt(Math.max(1, total)) / 2.1)));
}

/**
 * Seats on half-rings, outer rows holding more seats in proportion to their
 * length, sorted by angle so a wedge of consecutive seats is a slice of the
 * chamber. Always returns exactly `total` seats (0 for a non-positive total).
 */
export function hemicycleSeats(total: number, rows = hemicycleRows(total)): Seat[] {
  const n = Math.max(0, Math.floor(total));
  if (n === 0) return [];
  const rowCount = Math.max(1, Math.min(rows, n));
  const inner = OUTER * INNER_RATIO;
  const step = rowCount > 1 ? (OUTER - inner) / (rowCount - 1) : 0;
  const radii = Array.from({ length: rowCount }, (_, i) => (rowCount > 1 ? inner + i * step : (inner + OUTER) / 2));
  const sum = radii.reduce((a, b) => a + b, 0);
  // Largest-remainder rounding, so the rows add up to exactly n.
  const exact = radii.map((r) => (r / sum) * n);
  const counts = exact.map((e) => Math.floor(e));
  let left = n - counts.reduce((a, b) => a + b, 0);
  const order = exact.map((e, i) => ({ i, rem: e - Math.floor(e) })).sort((a, b) => b.rem - a.rem || b.i - a.i);
  for (let k = 0; left > 0; k = (k + 1) % order.length, left--) counts[order[k]!.i]! += 1;
  const minArc = Math.min(
    ...radii.map((r, i) => (counts[i]! > 1 ? (Math.PI * r) / (counts[i]! - 1) : Math.PI * r)),
  );
  const seatR = Math.max(0.6, Math.min(rowCount > 1 ? step : OUTER - inner, minArc) * 0.42);
  const seats: Seat[] = [];
  radii.forEach((r, i) => {
    const c = counts[i]!;
    for (let j = 0; j < c; j++) {
      const a = c > 1 ? (Math.PI * j) / (c - 1) : Math.PI / 2;
      seats.push({ x: CX - r * Math.cos(a), y: CY - r * Math.sin(a), r: seatR, a });
    }
  });
  // Ties (same angle on different rows) go outer row first, so a wedge grows evenly.
  return seats.sort((p, q) => p.a - q.a || Math.hypot(q.x - CX, q.y - CY) - Math.hypot(p.x - CX, p.y - CY));
}

/**
 * Deal seats in angle order: DEM, then OTH, then undecided (`null`), then GOP
 * from the right. Counts beyond `total` are clipped (GOP last), never overflow.
 */
export function dealSeats(total: number, seats: Partial<Record<Party, number>>): (Party | null)[] {
  const n = Math.max(0, Math.floor(total));
  const dem = Math.min(n, Math.max(0, seats.DEM ?? 0));
  const oth = Math.min(n - dem, Math.max(0, seats.OTH ?? 0));
  const gop = Math.min(n - dem - oth, Math.max(0, seats.GOP ?? 0));
  const open = n - dem - oth - gop;
  return [
    ...Array<Party>(dem).fill('DEM'),
    ...Array<Party>(oth).fill('OTH'),
    ...Array<null>(open).fill(null),
    ...Array<Party>(gop).fill('GOP'),
  ];
}
