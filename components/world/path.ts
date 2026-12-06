/**
 * The world's path (docs/world.md, owner 2026-12-06: "i dont want thr scrolling to only go down, after a while start
 * scrolling from the other cardinal directions and even diagonally, randomize it as you scroll so no two experiences
 * are the same, ensure that it remains fully smoothly"). Pure numbers, shared by the engine and its tests.
 *
 * The path is a line on the flat sheet before it bends. Its plane is the page's own: `x` across (right is positive)
 * and `r` down (down is positive), in page pixels. It starts straight down, the page as it is, and after `start` turns
 * into stretches, each heading one of the eight directions on screen (the cardinals and the diagonals), a few
 * viewports long, through eased turns. Its tangent always has length 1, so the camera, which travels along it one
 * pixel of arc per pixel scrolled, moves at a constant speed.
 *
 * The page's tiles are laid along it by `makeWalk` and never turned: each stays upright, as the page drew it, and only
 * its place follows the path, each as close after the last as clears it, so a stretch down the page stacks posts, one
 * across it lays them side by side and a diagonal one makes a sheared column, and no two tiles ever overlap.
 *
 * A path is drawn from its seed alone (`mulberry32`, lib/core/rng), lazily as the reader goes, so the same seed always
 * lays the same path, and a different seed per visit makes every visit its own.
 */

import { mulberry32 } from '@/lib/core/rng';

/** Where a turn's heading is between its two headings, 0 to 1: smootherstep, so curvature eases in and out from 0. */
const ease = (u: number) => u * u * u * (u * (u * 6 - 15) + 10);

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
/** The fixed gap between two tiles laid along the path, in px (each tile's slab is inset a little more inside it). */
export const GAP = 24;

export interface PathOptions {
  seed: number;
  /** Where the straight start ends and the first turn begins, in arc px; the arc is the page row until there. */
  start: number;
  /** The ribbon's half width along the straight start, and after it (it narrows over a viewport past `start`). */
  startBand: number;
  band: number;
  /** The viewport's height, px: stretch lengths are counted in it. */
  view: number;
  /**
   * Whether a stretch may run straight across the page, east or west (default yes). Not on a tall, narrow window (a
   * phone upright): there a post is nearly the window's width, so posts laid side by side would slide across the
   * screen, never one wholly in view. It wanders down, up and along the diagonals instead, where the post being read is
   * in the middle of the window (owner, 2026-12-06: "ensure the 3d works fully on mobile").
   */
  across?: boolean;
}

/** Whether heading `h` runs straight across the page (east or west). */
export const isAcross = (h: number): boolean => Math.abs(Math.abs(Math.sin(h)) - 1) < 1e-6;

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
  /** The ribbon's half width at arc `a`: the half side of the square a tile laid there may cover. */
  widthAt(a: number): number;
  /** Where the straight start ends and the first turn begins, in arc px. */
  readonly turnsAt: number;
  /**
   * How far the arcs `a0` to `a1` are from any arc where the path does not head straight down the page (heading 0), up
   * to `cap`: 0 where some of them turn or head elsewhere.
   */
  calm(a0: number, a1: number, cap: number): number;
  /** The stretches drawn so far, from the first turn. */
  readonly stretches: readonly Stretch[];
  /** Draw the path on to arc `a`. */
  ensure(a: number): void;
}

export function makePath(o: PathOptions): Path {
  const rng = mulberry32(o.seed);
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
  /**
   * How far point (x, r) at arc `a` clears every earlier part of the path: negative where they overlap. Each point holds
   * the square, `w` each side (`widthAt`), that any tile laid there may cover, since tiles are never turned.
   */
  const clearance = (x: number, r: number, a: number, w: number, extra: readonly number[] = []) => {
    let worst = Infinity;
    const far = APART * Math.max(o.band, o.startBand);
    for (let k = 0; k < extra.length; k += 3) {
      if (a - extra[k + 2] < far) continue;
      worst = Math.min(worst, Math.max(Math.abs(extra[k] - x), Math.abs(extra[k + 1] - r)) - w - widthAt(extra[k + 2]));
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
          worst = Math.min(worst, Math.max(Math.abs(list[k] - x), Math.abs(list[k + 1] - r)) - w - widthAt(b));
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
    return turns(to).some((t) => viable(to, t, o.view * 0.6, end, own, ex, er, depth - 1));
  };

  /** The headings a stretch may turn to from `from`: up to MAX_TURN either way, and not across where the window is narrow. */
  const turns = (from: number) =>
    [-3, -2, -1, 1, 2, 3].map((k) => from + (k * Math.PI) / 4).filter((to) => o.across !== false || !isAcross(to));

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
    const options = turns(from)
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
  const firstN = Math.round((o.view * STRETCH_MIN) / STEP);
  const turnsAt = o.start + firstN * STEP;
  {
    const n = firstN;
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
  const down = (h: number) => Math.abs(h - 2 * Math.PI * Math.round(h / (2 * Math.PI))) < 1e-9;
  const calm = (a0: number, a1: number, cap: number) => {
    if (a1 <= turnsAt) return Math.min(cap, turnsAt - a1);
    ensure(a1 + cap);
    // The run of arcs heading down that holds [a0, a1], if any: the straight start, or a stretch's straight part. The
    // stretches are in arc order and end to end, so only the one holding `a0` (or the one before it, at a shared end)
    // can: found by halving, so the look costs the same however long the path has grown.
    let lo = 0;
    let hi = stretches.length - 1;
    while (lo < hi) {
      const m = (lo + hi + 1) >> 1;
      if (stretches[m].a0 <= a0) lo = m;
      else hi = m - 1;
    }
    for (let i = Math.max(0, lo - 1); i < stretches.length; i++) {
      const s = stretches[i];
      const z0 = s.a0 + Math.ceil(s.turn / STEP) * STEP;
      const z1 = s.a0 + s.length;
      if (a1 < s.a0) break;
      if (!down(s.to) || a0 < z0 || a1 > z1) continue;
      return Math.min(cap, a0 - z0, i + 1 < stretches.length ? z1 - a1 : cap);
    }
    return 0;
  };
  return { at, widthAt, stretches, ensure, turnsAt, calm };
}

/**
 * How long a turn from heading `from` to `to` takes: long enough that its tightest point, where smootherstep's
 * curvature peaks at 1.875 times the mean, bends no tighter than `RADIUS_MIN` half widths of the ribbon.
 */
export function turnLength(from: number, to: number, band: number): number {
  return Math.max(STEP, 1.875 * Math.abs(to - from) * RADIUS_MIN * band);
}

/** A tile: one piece of the page laid whole, its rectangle on the page (`x` from the column's middle, rows down it). */
export interface Tile {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
}

/** A tile laid along the path: the arc it sits at, and how far it moved from the page (its place is the page's plus `dx`, `dr`). */
export interface Laid extends Tile {
  arc: number;
  dx: number;
  dr: number;
  /** Where the page has it: on the straight start, before the first turn. */
  still: boolean;
}

export interface Walk {
  /** The tiles, in the page's order, laid so far. */
  readonly tiles: readonly Laid[];
  /**
   * Add the page's blocks as rectangles: blocks whose rows overlap are one tile, laid whole; the tiles from the first
   * one these touch are laid again, in order.
   */
  add(rects: readonly Tile[]): void;
  /** The tile holding page row `row` (its first or last row included), if any. */
  holding(row: number): Laid | null;
  /** The arc a page row comes to on the path, through the tiles' middles; and the page row at an arc. */
  arcOf(row: number): number;
  rowAt(arc: number): number;
  /** Whether any tile lies within `pad` of point (x, r) on the plane. */
  near(x: number, r: number, pad: number): boolean;
}

/**
 * How far along the unit direction (tx, tr) tile `b` goes on from tile `a` before the two clear each other by `gap`:
 * the shorter of the steps that part them across (`x`) or down (`r`) the page. Heading down the page it is the two
 * tiles' half heights plus the gap, a stack; across, their half widths plus the gap, side by side; on a diagonal the
 * half heights plus the gap again, so each post steps down by its own height and sideways by as much, a sheared column.
 */
export const clearing = (a: Tile, b: Tile, tx: number, tr: number, gap: number) => {
  const across = (a.x1 - a.x0 + b.x1 - b.x0) / 2 + gap;
  const down = (a.y1 - a.y0 + b.y1 - b.y0) / 2 + gap;
  return Math.min(Math.abs(tx) > 1e-9 ? across / Math.abs(tx) : Infinity, Math.abs(tr) > 1e-9 ? down / Math.abs(tr) : Infinity);
};

/**
 * Lays the page's tiles along `path`, never turned. Until the first turn a tile is where the page has it, so the
 * straight start is the page itself. After it, each tile goes on from the last by the shortest step along the
 * direction of travel there that clears it by `gap` (`clearing`): stacked down a stretch heading down the page, side
 * by side across it, a sheared column on a diagonal, each post stepping down by its height plus the gap and sideways
 * by the same. Then it moves on along the path, 8px at a time, until its rectangle clears every tile laid before it
 * by `gap`, so in a turn no tile ever overlaps another.
 */
export function makeWalk(path: Path, gap = GAP): Walk {
  const tiles: Laid[] = [];
  const CELL = 1024;
  const grid = new Map<string, Laid[]>();
  const box = (t: Laid, pad: number, fn: (k: string) => void) => {
    const i0 = Math.floor((t.x0 + t.dx - pad) / CELL);
    const i1 = Math.floor((t.x1 + t.dx + pad) / CELL);
    const j0 = Math.floor((t.y0 + t.dr - pad) / CELL);
    const j1 = Math.floor((t.y1 + t.dr + pad) / CELL);
    for (let i = i0; i <= i1; i++) for (let j = j0; j <= j1; j++) fn(`${i},${j}`);
  };
  const mark = (t: Laid) =>
    box(t, 0, (k) => {
      const list = grid.get(k);
      if (list) list.push(t);
      else grid.set(k, [t]);
    });
  /** Whether `t`, laid as it is, keeps `gap` from every tile laid before it. */
  const clear = (t: Laid) => {
    let ok = true;
    box(t, gap, (k) => {
      if (!ok) return;
      for (const o of grid.get(k) ?? []) {
        if (o === t) continue;
        const sx = t.x0 + t.dx < o.x1 + o.dx + gap - 1e-6 && t.x1 + t.dx > o.x0 + o.dx - gap + 1e-6;
        const sr = t.y0 + t.dr < o.y1 + o.dr + gap - 1e-6 && t.y1 + t.dr > o.y0 + o.dr - gap + 1e-6;
        if (sx && sr) {
          ok = false;
          return;
        }
      }
    });
    return ok;
  };
  const pt: PathPoint = { x: 0, r: 0, heading: 0, tx: 0, tr: 1 };
  const lay = (i: number) => {
    const t = tiles[i];
    const prev = tiles[i - 1];
    const cy = (t.y0 + t.y1) / 2;
    if ((!prev || prev.still) && t.y1 <= path.turnsAt) {
      t.arc = cy;
      t.dx = t.dr = 0;
      t.still = true;
      mark(t);
      return;
    }
    t.still = false;
    path.at(prev.arc, pt);
    let a = prev.arc + clearing(prev, t, pt.tx, pt.tr, gap);
    path.at(a, pt);
    a = Math.max(a, prev.arc + clearing(prev, t, pt.tx, pt.tr, gap));
    // On along the path until it clears what is laid (bounded, though the path keeps its stretches apart).
    for (let k = 0; k < 4096; k++) {
      path.at(a, pt);
      t.dx = pt.x;
      t.dr = pt.r - cy;
      if (clear(t)) break;
      a += 8;
    }
    t.arc = a;
    mark(t);
  };
  const add = (rects: readonly Tile[]) => {
    const had = tiles.length;
    let from = Infinity;
    for (const r of [...rects].sort((p, q) => p.y0 - q.y0)) {
      if (!(r.y1 > r.y0)) continue;
      // The tiles it overlaps, [i, j): tiles are disjoint and in the page's order.
      let i = tiles.length;
      while (i > 0 && tiles[i - 1].y1 > r.y0) i--;
      let j = i;
      while (j < tiles.length && tiles[j].y0 < r.y1) j++;
      const t: Laid = { x0: r.x0, x1: r.x1, y0: r.y0, y1: r.y1, arc: 0, dx: 0, dr: 0, still: true };
      for (let k = i; k < j; k++) {
        t.x0 = Math.min(t.x0, tiles[k].x0);
        t.x1 = Math.max(t.x1, tiles[k].x1);
        t.y0 = Math.min(t.y0, tiles[k].y0);
        t.y1 = Math.max(t.y1, tiles[k].y1);
      }
      tiles.splice(i, j - i, t);
      from = Math.min(from, i);
    }
    if (from === Infinity) return;
    // Tiles only added after the last: the ones laid stay as they are, so the next batch costs only itself. Otherwise
    // every tile from the first touched is laid again, on a grid of the ones before it.
    if (from < had) {
      grid.clear();
      for (let i = 0; i < from; i++) mark(tiles[i]);
    }
    for (let i = from; i < tiles.length; i++) lay(i);
  };
  /** The last tile whose first row is at or before `row`, or -1. */
  const before = (row: number) => {
    let lo = 0;
    let hi = tiles.length - 1;
    let found = -1;
    while (lo <= hi) {
      const m = (lo + hi) >> 1;
      if (tiles[m].y0 <= row) {
        found = m;
        lo = m + 1;
      } else hi = m - 1;
    }
    return found;
  };
  const holding = (row: number) => {
    const i = before(row);
    // A row on the line between two tiles that touch belongs to the first.
    if (i > 0 && tiles[i - 1].y1 >= row) return tiles[i - 1];
    if (i >= 0 && tiles[i].y1 >= row) return tiles[i];
    return null;
  };
  const mid = (t: Tile) => (t.y0 + t.y1) / 2;
  /** Through the tiles' middles, (page row, arc): one for one before the first and after the last. */
  const arcOf = (row: number) => {
    const n = tiles.length;
    if (!n) return row;
    if (row <= mid(tiles[0])) return tiles[0].arc + row - mid(tiles[0]);
    if (row >= mid(tiles[n - 1])) return tiles[n - 1].arc + row - mid(tiles[n - 1]);
    let lo = 0;
    let hi = n - 1;
    while (hi - lo > 1) {
      const m = (lo + hi) >> 1;
      if (mid(tiles[m]) <= row) lo = m;
      else hi = m;
    }
    const a = tiles[lo];
    const b = tiles[hi];
    return a.arc + ((row - mid(a)) / (mid(b) - mid(a))) * (b.arc - a.arc);
  };
  const rowAt = (arc: number) => {
    const n = tiles.length;
    if (!n) return arc;
    if (arc <= tiles[0].arc) return mid(tiles[0]) + arc - tiles[0].arc;
    if (arc >= tiles[n - 1].arc) return mid(tiles[n - 1]) + arc - tiles[n - 1].arc;
    let lo = 0;
    let hi = n - 1;
    while (hi - lo > 1) {
      const m = (lo + hi) >> 1;
      if (tiles[m].arc <= arc) lo = m;
      else hi = m;
    }
    const a = tiles[lo];
    const b = tiles[hi];
    return mid(a) + ((arc - a.arc) / (b.arc - a.arc)) * (mid(b) - mid(a));
  };
  const near = (x: number, r: number, pad: number) => {
    const i0 = Math.floor((x - pad) / CELL);
    const i1 = Math.floor((x + pad) / CELL);
    const j0 = Math.floor((r - pad) / CELL);
    const j1 = Math.floor((r + pad) / CELL);
    for (let i = i0; i <= i1; i++) {
      for (let j = j0; j <= j1; j++) {
        for (const o of grid.get(`${i},${j}`) ?? []) {
          if (x > o.x0 + o.dx - pad && x < o.x1 + o.dx + pad && r > o.y0 + o.dr - pad && r < o.y1 + o.dr + pad) return true;
        }
      }
    }
    return false;
  };
  return { tiles, add, holding, arcOf, rowAt, near };
}

/** Where `rects`, in order of their first rows, has its first one at or after `row`. */
export function firstAt(rects: readonly Tile[], row: number): number {
  let lo = 0;
  let hi = rects.length;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (rects[m].y0 < row) lo = m + 1;
    else hi = m;
  }
  return lo;
}

/** Put `rect` into `rects`, kept in order of their first rows (after any with the same first row). */
export function insertByRow(rects: Tile[], rect: Tile): void {
  rects.splice(firstAt(rects, rect.y0 + 1e-9), 0, rect);
}

/**
 * The rows of the page a walk lays when the world is taken over at row `view` (the engine's `feed`): from a window
 * above it, which the bend shows still where the page has it, to `ahead` past it, and on as the camera goes. A long read
 * is never laid, nor its path drawn, all at once in the input that takes the page over.
 */
export const LAY_ABOVE = 1;
export const LAY_AHEAD = 12;
