/**
 * plot-geometry: the pure arithmetic the plot draws with (spec docs/superpowers/specs/2026-12-09-rmhcalculator-
 * redesign.md sections 5.4 and 6.6).
 *
 * None of this is mathematics about the functions. The model computes every point, the window and the ticks; these
 * functions only place what it returned on the page: a linear map from the model's coordinates to pixels, the runs a
 * pen draws (split at every `null` y, so an asymptote or a gap is never bridged), the minor rules between the model's
 * ticks, which tick labels fit, where the series' index tags sit, how long each run's pen takes, and which returned
 * point is nearest the pointer or the next one along for the keyboard. Nothing is interpolated or resampled.
 *
 * Pure and client-safe; tested by `__tests__/plot-geometry.product.test.ts`.
 */
import type { GraphPoint, GraphView } from '@/lib/rmhcalculator/types';

/** A returned point the pen puts down: its index in the series' `points` and its coordinates. */
export interface RunPoint {
  i: number;
  x: number;
  y: number;
}

/**
 * The stretches of a series the pen draws without lifting: every run is a list of consecutive points with a finite
 * y, and a `null` (or a non-finite y) ends the run. No run ever spans a point that is not finite.
 */
export function seriesRuns(points: readonly GraphPoint[]): RunPoint[][] {
  const runs: RunPoint[][] = [];
  let run: RunPoint[] = [];
  points.forEach(([x, y], i) => {
    if (y === null || !Number.isFinite(y) || !Number.isFinite(x)) {
      if (run.length) runs.push(run);
      run = [];
      return;
    }
    run.push({ i, x, y });
  });
  if (run.length) runs.push(run);
  return runs;
}

/** The plot's frame: the drawing's pixel size and the inset of the plot rectangle inside it. */
export interface PlotFrame {
  width: number;
  height: number;
  left: number;
  right: number;
  top: number;
  bottom: number;
}

export interface PlotScale {
  /** The plot rectangle in pixels. */
  x0: number;
  y0: number;
  w: number;
  h: number;
  sx: (x: number) => number;
  sy: (y: number) => number;
}

/** The linear map from the model's window to the plot rectangle. A window of no width or height maps to its middle. */
export function plotScale(view: GraphView, frame: PlotFrame): PlotScale {
  const x0 = frame.left;
  const y0 = frame.top;
  const w = Math.max(1, frame.width - frame.left - frame.right);
  const h = Math.max(1, frame.height - frame.top - frame.bottom);
  const xSpan = view.xMax - view.xMin || 1;
  const ySpan = view.yMax - view.yMin || 1;
  return {
    x0,
    y0,
    w,
    h,
    sx: (x) => x0 + ((x - view.xMin) / xSpan) * w,
    sy: (y) => y0 + ((view.yMax - y) / ySpan) * h,
  };
}

/** One run as an SVG path in pixels: a move to its first point and a line through the rest. */
export function runPath(run: readonly RunPoint[], scale: Pick<PlotScale, 'sx' | 'sy'>): string {
  return run.map((p, k) => `${k === 0 ? 'M' : 'L'}${scale.sx(p.x).toFixed(2)} ${scale.sy(p.y).toFixed(2)}`).join(' ');
}

/** The model's ticks inside [min, max], finite, sorted and without repeats. */
export function ticksInView(ticks: readonly number[], min: number, max: number): number[] {
  const out = [...new Set(ticks.filter((t) => Number.isFinite(t) && t >= min && t <= max))];
  return out.sort((a, b) => a - b);
}

/**
 * The minor rules: `divisions` equal parts between each pair of the model's ticks, and the same pitch carried on past
 * the first and the last tick to the window's edges, so the paper is ruled edge to edge. The major rules (the ticks
 * themselves) are not repeated. Nothing when there are fewer than two ticks to take a pitch from.
 */
export function minorTicks(ticks: readonly number[], min: number, max: number, divisions = 5): number[] {
  const major = ticksInView(ticks, min, max);
  if (major.length < 2 || divisions < 2) return [];
  // A window ruled finer than this is a model's mistake, not paper: stop ruling rather than draw thousands of lines.
  const CAP = 400;
  const out: number[] = [];
  for (let k = 0; k < major.length - 1 && out.length < CAP; k++) {
    const a = major[k];
    const step = (major[k + 1] - a) / divisions;
    for (let d = 1; d < divisions; d++) out.push(a + d * step);
  }
  const n = major.length;
  const firstStep = (major[1] - major[0]) / divisions;
  const lastStep = (major[n - 1] - major[n - 2]) / divisions;
  for (let v = major[0] - firstStep; v >= min && out.length < CAP; v -= firstStep) out.push(v);
  for (let v = major[n - 1] + lastStep; v <= max && out.length < CAP; v += lastStep) out.push(v);
  return out.sort((a, b) => a - b);
}

/**
 * Which labels fit along one axis: walking from the start, a label is kept when its extent does not reach within `gap`
 * pixels of the last kept one. `positions` are the labels' centres and `sizes` their extents along the axis, both in
 * pixels, in the order the labels are drawn. Returns the indices kept.
 */
export function fittingLabels(positions: readonly number[], sizes: readonly number[], gap = 6): number[] {
  const order = positions.map((p, i) => i).sort((a, b) => positions[a] - positions[b]);
  const kept: number[] = [];
  let end = Number.NEGATIVE_INFINITY;
  for (const i of order) {
    const start = positions[i] - sizes[i] / 2;
    if (start >= end + gap) {
      kept.push(i);
      end = positions[i] + sizes[i] / 2;
    }
  }
  return kept.sort((a, b) => a - b);
}

/**
 * Index tags beside the series: given each tag's wanted centre (in pixels, along one axis), move them apart so no two
 * centres are closer than `minGap`, keeping their order and staying inside [lo, hi]. Returns the new centres in the
 * input's order. A pure relaxation: tags that collide are pushed apart around their mean, then clamped.
 */
export function nudgeApart(wanted: readonly number[], minGap: number, lo: number, hi: number): number[] {
  const order = wanted.map((_, i) => i).sort((a, b) => wanted[a] - wanted[b]);
  // Clusters of tags that touch, each laid out evenly around the mean of what its members wanted.
  type Cluster = { members: number[]; centre: number };
  const clusters: Cluster[] = [];
  for (const i of order) {
    clusters.push({ members: [i], centre: wanted[i] });
    for (;;) {
      const n = clusters.length;
      if (n < 2) break;
      const a = clusters[n - 2];
      const b = clusters[n - 1];
      const aEnd = a.centre + ((a.members.length - 1) * minGap) / 2;
      const bStart = b.centre - ((b.members.length - 1) * minGap) / 2;
      if (bStart - aEnd >= minGap) break;
      const members = [...a.members, ...b.members];
      const centre = members.reduce((s, m) => s + wanted[m], 0) / members.length;
      clusters.splice(n - 2, 2, { members, centre });
    }
  }
  const out = new Array<number>(wanted.length);
  const span = Math.max(0, hi - lo);
  // The whole stack has to fit: if it cannot, the gap shrinks to what the range allows.
  const gap = wanted.length > 1 ? Math.min(minGap, span / (wanted.length - 1)) : minGap;
  let floor = lo;
  for (const c of clusters) {
    const size = (c.members.length - 1) * gap;
    const start = Math.max(floor, c.centre - size / 2);
    c.members.forEach((m, k) => (out[m] = start + k * gap));
    floor = start + size + gap;
  }
  // Push back down from the top edge, keeping the order and the gap.
  let ceil = hi;
  for (let k = order.length - 1; k >= 0; k--) {
    const m = order[k];
    if (out[m] > ceil) out[m] = ceil;
    ceil = out[m] - gap;
  }
  return out;
}

/** The last point of a series the pen put down inside the window, or null when none is in view. */
export function lastPointInView(points: readonly GraphPoint[], view: GraphView): RunPoint | null {
  for (let i = points.length - 1; i >= 0; i--) {
    const [x, y] = points[i];
    if (y === null || !Number.isFinite(y) || !Number.isFinite(x)) continue;
    if (x >= view.xMin && x <= view.xMax && y >= view.yMin && y <= view.yMax) return { i, x, y };
  }
  return null;
}

/** When a run's pen starts and how long it takes, in milliseconds from the series' own start. */
export interface RunTiming {
  delay: number;
  dur: number;
}

/**
 * How the pen draws a series (spec 6.6). A series in one run draws over `draw` on the eased curve. A series with
 * breaks draws its runs in order across x on a linear clock over `drawRuns`: run k starts at
 * `D × (x₀ − xMin) / (xMax − xMin)` and lasts `D × (its x-span) / (xMax − xMin)`, so the pen lifts where the model's
 * points stop and comes down again where they resume. Times are clamped to the window and never negative.
 */
export function runTimings(
  runs: readonly (readonly RunPoint[])[],
  view: Pick<GraphView, 'xMin' | 'xMax'>,
  { draw, drawRuns }: { draw: number; drawRuns: number },
): { eased: boolean; runs: RunTiming[] } {
  if (runs.length <= 1) return { eased: true, runs: runs.map(() => ({ delay: 0, dur: draw })) };
  const span = view.xMax - view.xMin;
  const at = (x: number) => (span > 0 ? Math.min(1, Math.max(0, (x - view.xMin) / span)) : 0);
  return {
    eased: false,
    runs: runs.map((run) => {
      const xs = run.map((p) => p.x);
      const start = at(Math.min(...xs));
      const end = at(Math.max(...xs));
      return { delay: Math.round(drawRuns * start), dur: Math.max(1, Math.round(drawRuns * (end - start))) };
    }),
  };
}

/** A returned point on the plot, in pixels, with the series it belongs to. */
export interface PlacedPoint {
  /** Series index. */
  s: number;
  /** Index in the series' `points`. */
  i: number;
  x: number;
  y: number;
  px: number;
  py: number;
}

/**
 * Every returned point the reticle may read, per series: finite and inside the window, in the order the model gave
 * them. Points outside the window are clipped from the drawing, so the reticle does not read them either.
 */
export function placedPoints(
  series: readonly { points: readonly GraphPoint[] }[],
  view: GraphView,
  scale: Pick<PlotScale, 'sx' | 'sy'>,
): PlacedPoint[][] {
  return series.map((s, si) => {
    const out: PlacedPoint[] = [];
    s.points.forEach(([x, y], i) => {
      if (y === null || !Number.isFinite(y) || !Number.isFinite(x)) return;
      if (x < view.xMin || x > view.xMax || y < view.yMin || y > view.yMax) return;
      out.push({ s: si, i, x, y, px: scale.sx(x), py: scale.sy(y) });
    });
    return out;
  });
}

/**
 * The returned point nearest the pointer (spec 5.4): first the nearest x of any series, then, among the series that
 * have a point at that x, the one nearest the pointer's y. Returns `[series, index into that series' placed points]`,
 * or null when nothing is in view.
 */
export function nearestPoint(placed: readonly PlacedPoint[][], px: number, py: number): [number, number] | null {
  let bestDx = Number.POSITIVE_INFINITY;
  for (const s of placed) for (const p of s) bestDx = Math.min(bestDx, Math.abs(p.px - px));
  if (!Number.isFinite(bestDx)) return null;
  let best: [number, number] | null = null;
  let bestDy = Number.POSITIVE_INFINITY;
  placed.forEach((s, si) => {
    s.forEach((p, k) => {
      if (Math.abs(Math.abs(p.px - px) - bestDx) > 0.5) return;
      const dy = Math.abs(p.py - py);
      if (dy < bestDy) {
        bestDy = dy;
        best = [si, k];
      }
    });
  });
  return best;
}

/**
 * The keyboard's next point (spec 5.4). Left and Right step to the previous and next returned point; Page Up and Page
 * Down move a tenth of the series' points; Home and End go to its first and last; Up and Down move to the previous and
 * next series that has a point in view, at its point nearest the current x. Returns null for a key that is not the
 * plot's.
 */
export function stepPoint(
  placed: readonly PlacedPoint[][],
  current: [number, number],
  key: string,
): [number, number] | null {
  const [s, k] = current;
  const here = placed[s];
  if (!here || here.length === 0) return null;
  const last = here.length - 1;
  const jump = Math.max(1, Math.round(here.length / 10));
  const clamp = (v: number) => Math.min(last, Math.max(0, v));
  switch (key) {
    case 'ArrowRight':
      return [s, clamp(k + 1)];
    case 'ArrowLeft':
      return [s, clamp(k - 1)];
    case 'PageDown':
      return [s, clamp(k + jump)];
    case 'PageUp':
      return [s, clamp(k - jump)];
    case 'Home':
      return [s, 0];
    case 'End':
      return [s, last];
    case 'ArrowDown':
    case 'ArrowUp': {
      const dir = key === 'ArrowDown' ? 1 : -1;
      const x = here[clamp(k)].x;
      for (let t = s + dir; t >= 0 && t < placed.length; t += dir) {
        const other = placed[t];
        if (!other.length) continue;
        let bi = 0;
        other.forEach((p, i) => {
          if (Math.abs(p.x - x) < Math.abs(other[bi].x - x)) bi = i;
        });
        return [t, bi];
      }
      return [s, clamp(k)];
    }
    default:
      return null;
  }
}

const MINUS = String.fromCharCode(0x2212);

/** A tick label: short, with the true minus sign (`−6`, never `-6`, which a right-to-left page can turn into `6-`). */
export function formatTick(n: number): string {
  if (n === 0 || Object.is(n, -0)) return '0';
  const abs = Math.abs(n);
  const text = abs >= 1e4 || abs < 1e-3 ? n.toExponential(1).replace('e+', 'e') : String(Math.round(n * 1000) / 1000);
  return text.replace(/-/g, MINUS);
}

/** A value the reticle or the points table reads out: up to six significant figures, with the true minus sign. */
export function formatValue(n: number): string {
  if (n === 0 || Object.is(n, -0)) return '0';
  const abs = Math.abs(n);
  const text = abs >= 1e6 || abs < 1e-4 ? n.toExponential(3).replace('e+', 'e') : String(Number(n.toPrecision(6)));
  return text.replace(/-/g, MINUS);
}
