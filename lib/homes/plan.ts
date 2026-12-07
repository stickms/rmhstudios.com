/**
 * RMHHomes, rent split: the floor plan as arithmetic (client-safe, pure).
 *
 * The building is a rectangle with a hallway-and-kitchen core running across it. The core's area is the shared share of
 * the rent, so the slider swells it; the rooms divide what is left in proportion to their points (area times feature
 * multipliers, `lib/homes/rent-split.ts`), packed by the squarified treemap of Bruls, Huizing and van Wijk (2000),
 * half of them above the core and half below. Our own implementation (`lib/homes/treemap.ts`).
 */
import { squarify } from './treemap';

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PlanRoomBox extends Box {
  index: number;
  /** Which side of the core the room is on; its door opens onto the core and its outer wall faces out. */
  side: 'top' | 'bottom';
}

export interface PlanLayout {
  core: Box;
  rooms: PlanRoomBox[];
}

/** The least the core is drawn at, so a 0% share still has a hallway to see (the label says the share). */
export const MIN_CORE = 0.08;

/** Split `points` into the two sides of the core so their sums are as even as a greedy pass makes them. */
export function sidesFor(points: readonly number[]): Array<'top' | 'bottom'> {
  const sides: Array<'top' | 'bottom'> = points.map(() => 'top');
  if (points.length < 2) return sides;
  let top = 0;
  let bottom = 0;
  points
    .map((p, i) => ({ p: Math.max(0, p), i }))
    .sort((a, b) => b.p - a.p || a.i - b.i)
    .forEach(({ p, i }) => {
      if (top <= bottom) {
        top += p;
        sides[i] = 'top';
      } else {
        bottom += p;
        sides[i] = 'bottom';
      }
    });
  return sides;
}

/**
 * Lay out `points` (one per room) in `box`, with a core of `sharedFraction` of the area (0 to 0.9) across the middle.
 * Every number is deterministic in the inputs, so a shared link shows the same plan.
 */
export function layoutPlan(points: readonly number[], sharedFraction: number, box: Box): PlanLayout {
  const f = Math.min(0.9, Math.max(MIN_CORE, sharedFraction));
  const sides = sidesFor(points);
  const sum = (side: 'top' | 'bottom') =>
    points.reduce((a, p, i) => (sides[i] === side ? a + Math.max(0, p) : a), 0);
  const topSum = sum('top');
  const bottomSum = sum('bottom');
  const all = topSum + bottomSum;
  const coreH = box.h * f;
  const roomsH = box.h - coreH;
  const topH = all > 0 ? (roomsH * topSum) / all : roomsH / 2;
  const bottomH = roomsH - topH;
  const core: Box = { x: box.x, y: box.y + topH, w: box.w, h: coreH };
  const rooms: PlanRoomBox[] = points.map((_, index) => ({ index, side: sides[index] ?? 'top', x: box.x, y: box.y, w: 0, h: 0 }));

  for (const side of ['top', 'bottom'] as const) {
    const idx = points.map((_, i) => i).filter((i) => sides[i] === side);
    if (idx.length === 0) continue;
    const gh = side === 'top' ? topH : bottomH;
    const y0 = side === 'top' ? box.y : core.y + core.h;
    const rects = squarify(idx.map((i) => Math.max(0, points[i] ?? 0)), box.w, gh);
    rects.forEach((r, k) => {
      const i = idx[k] as number;
      rooms[i] = { index: i, side, x: box.x + r.x * box.w, y: y0 + r.y * gh, w: r.w * box.w, h: r.h * gh };
    });
  }
  return { core, rooms };
}

/** The cent each room was lifted by when the amounts were rounded to add up: true when it holds a remainder cent. */
export function remainderRooms(
  totalCents: number,
  sharedShare: number,
  points: readonly number[],
  cents: readonly number[],
): boolean[] {
  const n = points.length;
  if (n === 0 || totalCents <= 0) return [];
  const sharedAll = Math.round(totalCents * Math.min(1, Math.max(0, sharedShare)));
  const pointSum = points.reduce((a, b) => a + b, 0);
  return points.map((p, i) => {
    const exact = sharedAll / n + (pointSum > 0 ? ((totalCents - sharedAll) * p) / pointSum : (totalCents - sharedAll) / n);
    return (cents[i] ?? 0) > Math.floor(exact) && (cents[i] ?? 0) - exact > 0.0001;
  });
}
