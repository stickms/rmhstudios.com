/**
 * The world's path (docs/world.md, owner 2026-12-06: "i dont want thr scrolling to only go down, after a while start
 * scrolling from the other cardinal directions and even diagonally, randomize it as you scroll so no two experiences
 * are the same, ensure that it remains fully smoothly"). Pure numbers, shared by the engine and its tests.
 *
 * The page is laid on the flat sheet along a path before the sheet is bent. Its plane is the page's own: `x` across
 * (right is positive) and `r` down (down is positive), in page pixels. The path starts straight down, the page as it
 * is, and after `start` turns into stretches, each heading one of the eight directions on screen (the cardinals and
 * the diagonals), a few posts long, through eased turns. Scroll moves along it one pixel of arc per pixel scrolled, at
 * a constant speed: its tangent always has length 1, and page rows are arcs along it one for one. The engine lays
 * each piece of the page whole about its middle row, turned to the heading there, and turns the camera with the path.
 *
 * A path is drawn from its seed alone (`mulberry`), lazily as the reader goes, so the same seed always lays the same
 * path, and a different seed per visit makes every visit its own.
 */

/** Where a turn's heading is between its two headings, 0 to 1: smootherstep, so curvature eases in and out from 0. */
const ease = (u: number) => u * u * u * (u * (u * 6 - 15) + 10);

/** A seeded random number generator: the same seed, the same numbers. */
export function mulberry(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The arc between samples of the path, in px. */
export const STEP = 16;
/** The sharpest change of heading from one stretch to the next: 135 degrees. */
export const MAX_TURN = (3 * Math.PI) / 4;
/** A stretch's straight part, in viewport heights, before its turn into the next. */
export const STRETCH_MIN = 1;
export const STRETCH_MAX = 2.2;
/** The tightest a turn bends, as a multiple of the ribbon's half width: its inner edge never folds. */
export const RADIUS_MIN = 1.25;
/** How much farther apart than its arc two points must be before they count as different parts of the path. */
export const APART = 4;

export interface PathOptions {
  seed: number;
  /** Where the straight start ends and the first turn begins, in arc px; the arc is the page row until there. */
  start: number;
  /** The ribbon's half width along the straight start, and after it (it narrows over a viewport past `start`). */
  startBand: number;
  band: number;
  /** The viewport's height, px: stretch lengths are counted in it. */
  view: number;
}

export interface Stretch {
  /** Where it starts (its turn first, then its straight part), its turn's length and its whole length, in arc px. */
  a0: number;
  turn: number;
  length: number;
  /** The heading it turns from and the one it holds: 0 is down, a quarter turn right, a half turn up. */
  from: number;
  to: number;
}

export interface PathPoint {
  x: number;
  r: number;
  /** The heading there, and its unit tangent (x, r). */
  heading: number;
  tx: number;
  tr: number;
}

export interface Path {
  /** The point at arc `a`, extending the path as far as it needs. Before `start` the path is the page: (0, a). */
  at(a: number, out?: PathPoint): PathPoint;
  /** The ribbon's half width at arc `a`. */
  widthAt(a: number): number;
  /** The stretches drawn so far, from the first turn. */
  readonly stretches: readonly Stretch[];
  /** Draw the path on to arc `a`. */
  ensure(a: number): void;
}

export function makePath(o: PathOptions): Path {
  const rng = mulberry(o.seed);
  const xs: number[] = [0];
  const rs: number[] = [o.start];
  const hs: number[] = [0];
  const stretches: Stretch[] = [];
  const widthAt = (a: number) => {
    if (a <= o.start) return o.startBand;
    return o.startBand + (o.band - o.startBand) * ease(Math.min(1, (a - o.start) / o.view));
  };

  // Every sample laid so far, bucketed for the look a new stretch takes at what is already there.
  const cell = 2 * Math.max(o.band, o.startBand);
  const grid = new Map<string, number[]>();
  const keyOf = (x: number, r: number) => `${Math.floor(x / cell)},${Math.floor(r / cell)}`;
  /** The centre of everything laid so far: the path leans away from it. */
  let sumX = 0;
  let sumR = 0;
  let count = 0;
  const mark = (x: number, r: number, a: number) => {
    sumX += x;
    sumR += r;
    count++;
    const k = keyOf(x, r);
    const list = grid.get(k);
    if (list) list.push(x, r, a);
    else grid.set(k, [x, r, a]);
  };
  // The straight start, from a little above the page's top.
  // (A path that never turns, `start` past any page, has nothing to keep clear of.)
  if (o.start < 1e7) for (let a = Math.min(0, o.start) - o.startBand; a <= o.start; a += STEP * 4) mark(0, a, a);
  /** How far point (x, r) at arc `a`, `w` wide, clears every earlier part of the path: negative where they overlap. */
  const clearance = (x: number, r: number, a: number, w: number, extra: readonly number[] = []) => {
    let worst = Infinity;
    const far = APART * Math.max(o.band, o.startBand);
    for (let k = 0; k < extra.length; k += 3) {
      if (a - extra[k + 2] < far) continue;
      worst = Math.min(worst, Math.hypot(extra[k] - x, extra[k + 1] - r) - w - widthAt(extra[k + 2]));
    }
    const cx = Math.floor(x / cell);
    const cr = Math.floor(r / cell);
    for (let i = -1; i <= 1; i++) {
      for (let j = -1; j <= 1; j++) {
        const list = grid.get(`${cx + i},${cr + j}`);
        if (!list) continue;
        for (let k = 0; k < list.length; k += 3) {
          const b = list[k + 2];
          if (a - b < far) continue;
          worst = Math.min(worst, Math.hypot(list[k] - x, list[k + 1] - r) - w - widthAt(b));
        }
      }
    }
    return worst;
  };

  /** The samples a stretch would lay from the path's end: its turn from `from` to `to`, then `straight` px on. */
  const trace = (from: number, to: number, straight: number, x0 = xs[xs.length - 1], r0 = rs[rs.length - 1]) => {
    const turn = turnLength(from, to, o.band);
    const n = Math.round((turn + straight) / STEP);
    const out: number[] = [];
    let x = x0;
    let r = r0;
    for (let i = 0; i < n; i++) {
      const mid = (i + 0.5) * STEP;
      const h = mid < turn ? from + (to - from) * ease(mid / turn) : to;
      x += Math.sin(h) * STEP;
      r += Math.cos(h) * STEP;
      const end = (i + 1) * STEP;
      out.push(x, r, end < turn ? from + (to - from) * ease(end / turn) : to);
    }
    return { turn, out };
  };
  /** Whether a stretch from the path's end (or from `x0`, `r0`) clears the path, and `extra` samples ([x, r, a]...). */
  const fits = (from: number, to: number, straight: number, a0: number, extra: readonly number[] = [], x0?: number, r0?: number) => {
    const { out } = trace(from, to, straight, x0, r0);
    for (let i = 0; i < out.length; i += 3 * 4) {
      const a = a0 + (i / 3 + 1) * STEP;
      if (clearance(out[i], out[i + 1], a, widthAt(a), extra) < 0) return false;
    }
    return true;
  };

  /**
   * Whether a stretch from (x0, r0) at arc a0 fits, with `extra` samples laid ahead of it, and leaves `depth` more short
   * stretches somewhere to go: the look ahead that keeps the path from boxing itself in.
   */
  const viable = (from: number, to: number, straight: number, a0: number, extra: readonly number[], x0: number, r0: number, depth: number): boolean => {
    if (!fits(from, to, straight, a0, extra, x0, r0)) return false;
    if (depth === 0) return true;
    const { out } = trace(from, to, straight, x0, r0);
    const own = [...extra];
    for (let i = 0; i < out.length; i += 3 * 4) own.push(out[i], out[i + 1], a0 + (i / 3 + 1) * STEP);
    const end = a0 + (out.length / 3) * STEP;
    const ex = out[out.length - 3];
    const er = out[out.length - 2];
    return [-3, -2, -1, 1, 2, 3].some((k) => viable(to, to + (k * Math.PI) / 4, o.view * 0.6, end, own, ex, er, depth - 1));
  };

  const next = () => {
    const a0 = o.start + (xs.length - 1) * STEP;
    const from = hs[hs.length - 1];
    const x = xs[xs.length - 1];
    const r = rs[rs.length - 1];
    // Away from where the path has been, as a lean on the draw, so it seldom boxes itself in.
    let ox = x - sumX / Math.max(1, count);
    let or = r - sumR / Math.max(1, count);
    const d = Math.hypot(ox, or) || 1;
    ox /= d;
    or /= d;
    const options = [-3, -2, -1, 1, 2, 3]
      .map((k) => from + (k * Math.PI) / 4)
      .map((to) => ({ to, score: rng() + 0.45 * (Math.sin(to) * ox + Math.cos(to) * or) }))
      .sort((p, q) => q.score - p.score);
    const want = o.view * (STRETCH_MIN + (STRETCH_MAX - STRETCH_MIN) * rng());
    // Shorter if that is all there is room for; longer, out of a corner, if even that is not.
    const lengths = [want, Math.max(o.view * STRETCH_MIN, want * 0.6), o.view * 0.6, o.view * 3, o.view * 4.5];
    let pick: { to: number; straight: number } | null = null;
    let fallback: { to: number; straight: number } | null = null;
    for (const straight of lengths) {
      for (const { to } of options) {
        if (!fits(from, to, straight, a0)) continue;
        fallback ??= { to, straight };
        // And somewhere to go after it, two stretches on, clear of it too.
        if (viable(from, to, straight, a0, [], xs[xs.length - 1], rs[rs.length - 1], 2)) {
          pick = { to, straight };
          break;
        }
      }
      if (pick) break;
    }
    pick ??= fallback ?? { to: options[0].to, straight: o.view * 0.6 };
    const { turn, out } = trace(from, pick.to, pick.straight);
    for (let i = 0; i < out.length; i += 3) {
      xs.push(out[i]);
      rs.push(out[i + 1]);
      hs.push(out[i + 2]);
      if ((xs.length - 1) % 4 === 0) mark(out[i], out[i + 1], o.start + (xs.length - 1) * STEP);
    }
    stretches.push({ a0, turn, length: (out.length / 3) * STEP, from, to: pick.to });
  };

  // The straight start runs on one stretch's straight part past `start` before the first turn.
  {
    const n = Math.round((o.view * STRETCH_MIN) / STEP);
    for (let i = 1; i <= n; i++) {
      xs.push(0);
      rs.push(o.start + i * STEP);
      hs.push(0);
      if (i % 4 === 0) mark(0, o.start + i * STEP, o.start + i * STEP);
    }
  }

  const ensure = (a: number) => {
    while (o.start + (xs.length - 1) * STEP < a + STEP) next();
  };
  const at = (a: number, out: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 }) => {
    if (a <= o.start) {
      out.x = 0;
      out.r = a;
      out.heading = 0;
      out.tx = 0;
      out.tr = 1;
      return out;
    }
    ensure(a);
    const u = (a - o.start) / STEP;
    const i = Math.min(xs.length - 2, Math.floor(u));
    const f = u - i;
    out.x = xs[i] + (xs[i + 1] - xs[i]) * f;
    out.r = rs[i] + (rs[i + 1] - rs[i]) * f;
    out.heading = hs[i] + (hs[i + 1] - hs[i]) * f;
    out.tx = Math.sin(out.heading);
    out.tr = Math.cos(out.heading);
    return out;
  };
  return { at, widthAt, stretches, ensure };
}

/**
 * How long a turn from heading `from` to `to` takes: long enough that its tightest point, where smootherstep's
 * curvature peaks at 1.875 times the mean, bends no tighter than `RADIUS_MIN` half widths of the ribbon.
 */
export function turnLength(from: number, to: number, band: number): number {
  return Math.max(STEP, 1.875 * Math.abs(to - from) * RADIUS_MIN * band);
}
