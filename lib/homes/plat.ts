/**
 * The plat sheet's arithmetic (client-safe, pure): the price distribution behind the ruler, the lot-bins that replace
 * pins when the map is zoomed out, and the greedy pass that keeps pins from lying on top of each other. The map
 * component projects listings to screen pixels; everything here works on those pixels, so it is cheap and testable
 * without a map.
 */
import { LOT_CODES, type LotCode } from './lot';
import type { PropertyType } from './types';

/** A listing as the plat sees it: where it is on screen, what it asks and what it is built of. */
export interface PlatPoint {
  id: string;
  x: number;
  y: number;
  price: number;
  type: PropertyType;
}

export const median = (values: readonly number[]): number => {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = sorted.length >> 1;
  return sorted.length % 2 ? (sorted[mid] as number) : ((sorted[mid - 1] as number) + (sorted[mid] as number)) / 2;
};

/** "$1.9k", "$389k", "$1.2M": a price in a pin or a bin, three characters of figure at most. */
export function compactPrice(price: number): string {
  if (!Number.isFinite(price) || price <= 0) return '—';
  if (price >= 1_000_000) return `$${(price / 1_000_000).toFixed(price >= 10_000_000 ? 0 : 1).replace(/\.0$/, '')}M`;
  if (price >= 1000) return `$${(price / 1000).toFixed(price >= 100_000 ? 0 : 1).replace(/\.0$/, '')}k`;
  return `$${Math.round(price)}`;
}

/* ── the ruler ───────────────────────────────────────────────────────────── */

export interface Ruler {
  /** The domain the bars span, rounded outward to a round figure. */
  min: number;
  max: number;
  /** One count per bar. */
  bars: number[];
  /** The step one arrow key moves a handle (one bar's width, rounded). */
  step: number;
}

const NICE = [1, 2, 2.5, 5, 10];
/** Round a width up to a 1-2-2.5-5 figure, so handles land on figures a person would say. */
function niceStep(raw: number): number {
  if (raw <= 0) return 1;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const n = NICE.find((c) => c * mag >= raw) ?? 10;
  return n * mag;
}

/** The distribution of `prices` over `barCount` bars, spanning from a round floor to a round ceiling. */
export function buildRuler(prices: readonly number[], barCount = 24): Ruler {
  const real = prices.filter((p) => Number.isFinite(p) && p > 0);
  if (real.length === 0) return { min: 0, max: 0, bars: new Array<number>(barCount).fill(0), step: 1 };
  const lo = Math.min(...real);
  const hi = Math.max(...real);
  const step = niceStep((hi - lo || hi) / barCount);
  const min = Math.floor(lo / step) * step;
  const max = Math.max(min + step * barCount, Math.ceil(hi / step) * step);
  const width = (max - min) / barCount;
  const bars = new Array<number>(barCount).fill(0);
  for (const p of real) {
    const i = Math.min(barCount - 1, Math.max(0, Math.floor((p - min) / width)));
    bars[i] = (bars[i] as number) + 1;
  }
  return { min, max, bars, step: Math.max(1, Math.round(width)) };
}

/** Which bars a [lo, hi] range covers (a bar is inside when its centre is). */
export function barInside(ruler: Ruler, index: number, lo: number | undefined, hi: number | undefined): boolean {
  const width = (ruler.max - ruler.min) / ruler.bars.length;
  const centre = ruler.min + width * (index + 0.5);
  return (lo == null || centre >= lo) && (hi == null || centre <= hi);
}

/* ── the lot-bins ────────────────────────────────────────────────────────── */

export interface LotBin {
  key: string;
  /** The square's top-left corner and side, in screen pixels. */
  x: number;
  y: number;
  size: number;
  count: number;
  median: number;
  /** The commonest type's code: the square's fill and the letter it carries. */
  code: LotCode;
  ids: string[];
}

/** The bin side for a zoom: 64px when the map shows a country, 8px when it shows a district. */
export function binSize(zoom: number): number {
  return Math.round(Math.min(64, Math.max(8, 64 - (zoom - 3) * 8)));
}

/** Bucket projected points into a square grid, one bin per occupied square. O(n). */
export function binPoints(points: readonly PlatPoint[], size: number): LotBin[] {
  const cells = new Map<string, PlatPoint[]>();
  for (const p of points) {
    const key = `${Math.floor(p.x / size)}:${Math.floor(p.y / size)}`;
    const cell = cells.get(key);
    if (cell) cell.push(p);
    else cells.set(key, [p]);
  }
  const bins: LotBin[] = [];
  for (const [key, members] of cells) {
    const [cx = 0, cy = 0] = key.split(':').map(Number);
    const tally = new Map<LotCode['fill'], { n: number; code: LotCode }>();
    for (const m of members) {
      const code = LOT_CODES[m.type];
      const t = tally.get(code.fill);
      if (t) t.n += 1;
      else tally.set(code.fill, { n: 1, code });
    }
    let top: { n: number; code: LotCode } | undefined;
    for (const t of tally.values()) if (!top || t.n > top.n) top = t;
    bins.push({
      key,
      x: cx * size,
      y: cy * size,
      size,
      count: members.length,
      median: median(members.map((m) => m.price)),
      code: (top as { code: LotCode }).code,
      ids: members.map((m) => m.id),
    });
  }
  return bins;
}

/* ── pins that do not pile up ────────────────────────────────────────────── */

export interface PinResult {
  /** Pins drawn in full, highest price first. */
  shown: PlatPoint[];
  /** Pins that lost their place to a dearer neighbour: drawn as small ink dots. */
  dots: PlatPoint[];
}

/**
 * Greedy overlap pass: the dearer lot keeps its pin, a cheaper one that would overlap it becomes a dot. `w` and `h`
 * are the pin's box (the roof peak included). At most `cap` pins are drawn in full, so a dense result stays light.
 */
export function resolvePins(points: readonly PlatPoint[], w = 46, h = 30, cap = 200): PinResult {
  const ranked = [...points].sort((a, b) => b.price - a.price || a.id.localeCompare(b.id));
  const shown: PlatPoint[] = [];
  const dots: PlatPoint[] = [];
  for (const p of ranked) {
    // A pin hangs from its point: the box runs up from y, and spreads half a width either side of x.
    const hit = shown.some((q) => Math.abs(q.x - p.x) < w && Math.abs(q.y - p.y) < h);
    if (hit || shown.length >= cap) dots.push(p);
    else shown.push(p);
  }
  return { shown, dots };
}
