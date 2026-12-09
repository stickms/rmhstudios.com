/**
 * The capsule's track as pure geometry (chrome/Rail.tsx draws it). The track is a row of cells, each a stretch of the
 * tape: on the journey one per chapter, on any other page one per rest stop (the cell is the stretch nearer to that
 * stop than to any other). A cell is never narrower than its floor (32px for a chapter, 12px for a stop), so a short
 * chapter can still be pressed; the cells that are not at their floor share what is left in proportion to the tape
 * they cover. The dot and the travelled part follow the same map, so the dot always stands inside the cell of the
 * place the reader is at.
 *
 * All positions are logical: measured from the track's inline start, which is the left in English and the right in
 * Arabic. `a` and `b` are fractions of the tape's travel, 0 to 1.
 */

import { clampTravel } from '../tape/tape-math';

export interface Cell {
  id: string;
  label: string;
  /** Where the cell begins and ends on the tape, as fractions of its travel. */
  a: number;
  b: number;
}

export interface Laid extends Cell {
  /** Where the cell begins along the track and how long it is, px. */
  x: number;
  w: number;
}

/** The narrowest a chapter's cell may be, and a stop's, px. */
export const CHAPTER_MIN = 32;
export const STOP_MIN = 12;
/** The gap between two cells, px. */
export const CELL_GAP = 3;

const unit = (n: number) => clampTravel(n, 0, 1);

/**
 * One cell per rest stop. The cell borders sit halfway between neighbouring stops, so pressing a cell is pressing
 * the stop nearest to the pressed place. `stops` are tape positions in px and `max` the tape's travel.
 */
export function cellsOfStops(stops: number[], max: number): Cell[] {
  if (!(max > 0)) return [];
  const fs: number[] = [];
  for (const s of [...stops].sort((p, q) => p - q)) {
    const f = unit(s / max);
    if (!fs.length || f - fs[fs.length - 1]! > 0.5 / max) fs.push(f);
  }
  if (fs.length < 2) return [];
  return fs.map((f, i) => ({
    id: String(i),
    label: '',
    a: i === 0 ? 0 : (fs[i - 1]! + f) / 2,
    b: i === fs.length - 1 ? 1 : (f + fs[i + 1]!) / 2,
  }));
}

/** Lays the cells along a track `width` px long, each at least `min` px, `gap` px apart. */
export function layoutCells(cells: Cell[], width: number, min: number, gap = CELL_GAP): Laid[] {
  const n = cells.length;
  if (!n || !(width > 0)) return [];
  const avail = Math.max(1, width - gap * (n - 1));
  // Too many cells to give each its floor: the floor shrinks to what fits.
  const floor = Math.min(min, avail / n);
  const weight = cells.map((c) => Math.max(1e-6, c.b - c.a));
  const fixed: (number | null)[] = cells.map(() => null);
  for (let pass = 0; pass < n; pass += 1) {
    let left = avail;
    let wsum = 0;
    fixed.forEach((f, i) => {
      if (f === null) wsum += weight[i]!;
      else left -= f;
    });
    let again = false;
    fixed.forEach((f, i) => {
      if (f === null && (weight[i]! / wsum) * left < floor) {
        fixed[i] = floor;
        again = true;
      }
    });
    if (!again) break;
  }
  let left = avail;
  let wsum = 0;
  fixed.forEach((f, i) => {
    if (f === null) wsum += weight[i]!;
    else left -= f;
  });
  let x = 0;
  return cells.map((c, i) => {
    const w = fixed[i] ?? (weight[i]! / wsum) * left;
    const out = { ...c, x, w };
    x += w + gap;
    return out;
  });
}

/** Where along the track the tape fraction `f` is drawn. */
export function xOfFraction(laid: Laid[], f: number): number {
  if (!laid.length) return 0;
  let hit = laid[0]!;
  for (const c of laid) if (f >= c.a - 1e-9) hit = c;
  const span = hit.b - hit.a;
  return hit.x + (span > 0 ? unit((f - hit.a) / span) : 0) * hit.w;
}

/** The index of the cell under the track position `x` (the gap after a cell belongs to it). */
export function cellAtX(laid: Laid[], x: number): number {
  let hit = 0;
  laid.forEach((c, i) => {
    if (x >= c.x - CELL_GAP / 2) hit = i;
  });
  return hit;
}

/** The tape fraction drawn at the track position `x`. */
export function fractionOfX(laid: Laid[], x: number): number {
  if (!laid.length) return 0;
  const c = laid[cellAtX(laid, x)]!;
  return unit(c.a + unit((x - c.x) / Math.max(1, c.w)) * (c.b - c.a));
}

/**
 * The rest stop nearest to a tape position (both px). A drag that lets go, and a press on the track, end here: the tape
 * never stays between stops.
 */
export function restNear(stops: number[], at: number): number {
  let best = at;
  let d = Infinity;
  for (const s of stops) {
    const e = Math.abs(s - at);
    if (e < d) {
      d = e;
      best = s;
    }
  }
  return best;
}

/** The stop a larger step goes to on a page without chapters: three stops on or back from the stop nearest to `at`. */
export function bigStep(stops: number[], at: number, dir: 1 | -1): number {
  if (!stops.length) return at;
  const sorted = [...stops].sort((p, q) => p - q);
  let i = 0;
  sorted.forEach((s, k) => {
    if (Math.abs(s - at) < Math.abs(sorted[i]! - at)) i = k;
  });
  return sorted[Math.min(sorted.length - 1, Math.max(0, i + 3 * dir))]!;
}

/**
 * The first rest stop of a chapter that begins at tape position `start`: the first stop where the reader's line (`lead`
 * px in from the screen's edge) is over the chapter, which is where the bar's name turns to the chapter's. Without
 * such a stop, the stop nearest the chapter's start.
 */
export function firstStopOf(stops: number[], start: number, lead: number): number {
  const from = start - lead - 2;
  const sorted = [...stops].sort((p, q) => p - q);
  return sorted.find((s) => s >= from) ?? restNear(stops, start);
}
