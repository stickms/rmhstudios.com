/**
 * Rebar & Rutabaga, the maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md):
 * the few pure shape helpers every hand-built page may share. The spec bans straight lines, rectangles, arcs, circles
 * and simple bezier curves from what the reader sees, so every outline here is drawn from many short straight steps
 * whose positions wander by several octaves of seeded noise: a blob, a torn sheet, a wobbling stroke. Nothing here
 * decides a look: each page picks its own seeds, roughness and spikes, and composes the shapes itself.
 *
 * Pure and deterministic: the same options give the same path on the server and the client, so hydration matches.
 */
import { mulberry32 } from '@/lib/core/rng';

export type Pt = readonly [number, number];

/** A seeded random stream in [0, 1). */
export const rng = (seed: number) => mulberry32(seed);

const round = (n: number) => Math.round(n * 100) / 100;

/**
 * Every outline here is a pure function of its options, and the pages draw hundreds of them, so a string-returning
 * shape is computed once per set of options and kept. A page's React tree renders several times after it loads (each
 * translation namespace that lands renders every component that translates), and on the front page re-drawing the
 * shapes was most of the ~670 ms those renders cost (measured on the production build). The server keeps them too,
 * across requests. A running boil asks with a new `t` every tick: those are drawn fresh and never kept.
 */
const MEMO_MAX = 1500;
function memo<A extends object>(fn: (a: A) => string): (a: A) => string {
  const cache = new Map<string, string>();
  return (a) => {
    if ((a as { t?: number }).t) return fn(a);
    const k = JSON.stringify(a);
    let v = cache.get(k);
    if (v === undefined) {
      if (cache.size >= MEMO_MAX) cache.clear();
      v = fn(a);
      cache.set(k, v);
    }
    return v;
  };
}

/**
 * Periodic value noise over a loop of `period` cells, smoothed with a cosine ramp, summed over `octaves` with
 * halving amplitude. `u` is in cells; `t` slides the phase of each octave at a different speed so the shape boils
 * rather than spins. Returns roughly -1..1.
 */
function loopNoise(seed: number, period: number, octaves: number): (u: number, t: number) => number {
  const tables: number[][] = [];
  const speeds: number[] = [];
  const r = rng(seed);
  for (let o = 0; o < octaves; o++) {
    const cells = period * 2 ** o;
    tables.push(Array.from({ length: cells }, () => r() * 2 - 1));
    speeds.push((r() * 2 - 1) * (1 + o * 0.7));
  }
  return (u, t) => {
    let sum = 0;
    let amp = 1;
    let norm = 0;
    for (let o = 0; o < octaves; o++) {
      const table = tables[o]!;
      const cells = table.length;
      const x = (((u * 2 ** o + t * speeds[o]! * cells * 0.15) % cells) + cells) % cells;
      const i = Math.floor(x);
      const f = x - i;
      const s = (1 - Math.cos(f * Math.PI)) / 2;
      sum += amp * (table[i]! * (1 - s) + table[(i + 1) % cells]! * s);
      norm += amp;
      amp *= 0.5;
    }
    return sum / norm;
  };
}

export interface BlobOptions {
  seed: number;
  cx: number;
  cy: number;
  r: number;
  /** Vertices around the outline; at least 96. */
  points?: number;
  /** How far the radius wanders, as a share of `r` (default 0.22). */
  roughness?: number;
  /** Extra high-frequency splatter, as a share of `r` (default 0.04): sharp, uneven teeth. */
  spikes?: number;
  /** Squash: horizontal over vertical stretch (default 1). */
  aspect?: number;
  /** Animation phase; 0 for the still shape. */
  t?: number;
}

/** The outline points of a blob. */
export function blobPoints({ seed, cx, cy, r, points = 120, roughness = 0.22, spikes = 0.04, aspect = 1, t = 0 }: BlobOptions): Pt[] {
  const n = Math.max(96, points);
  const noise = loopNoise(seed, 5, 4);
  const teeth = rng(seed ^ 0x9e3779b9);
  const jag = Array.from({ length: n }, () => teeth() * 2 - 1);
  const out: Pt[] = [];
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    // Teeth flicker with t too, but slowly, so they never shimmer.
    const tooth = jag[i]! * Math.cos(t * 3 + i);
    const rr = r * (1 + roughness * noise((i / n) * 5, t) * 1.6 + spikes * tooth);
    out.push([cx + Math.cos(a) * rr * aspect, cy + Math.sin(a) * rr]);
  }
  return out;
}

const toPath = (pts: readonly Pt[], close: boolean) =>
  pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${round(x)} ${round(y)}`).join('') + (close ? 'Z' : '');

/** A closed blob as an SVG path (`M…L…Z`, straight steps only). */
export const blobPath = memo((opts: BlobOptions) => toPath(blobPoints(opts), true));

export interface TornOptions {
  seed: number;
  w: number;
  h: number;
  /** How deep the tear bites, in user units (default 2% of the shorter side, at least 3). */
  tear?: number;
  /** Points per side; at least 40. */
  perSide?: number;
  t?: number;
}

/** The outline points of a torn sheet: a w×h box whose four sides are ragged and whose corners are bitten. */
export function tornPoints({ seed, w, h, tear, perSide = 48, t = 0 }: TornOptions): Pt[] {
  const depth = tear ?? Math.max(3, Math.min(w, h) * 0.02);
  const n = Math.max(40, perSide);
  const noise = loopNoise(seed, 12, 4);
  const r = rng(seed + 17);
  const out: Pt[] = [];
  const side = (k: number, from: Pt, to: Pt, nx: number, ny: number) => {
    for (let i = 0; i < n; i++) {
      const f = i / n;
      const u = k * 3 + f * 3;
      const bite = depth * (0.5 + 0.5 * noise(u, t)) + depth * 0.6 * (r() - 0.5);
      out.push([from[0] + (to[0] - from[0]) * f + nx * bite, from[1] + (to[1] - from[1]) * f + ny * bite]);
    }
  };
  side(0, [0, 0], [w, 0], 0, 1);
  side(1, [w, 0], [w, h], -1, 0);
  side(2, [w, h], [0, h], 0, -1);
  side(3, [0, h], [0, 0], 1, 0);
  return out;
}

/** A torn sheet as an SVG path. */
export const tornRectPath = memo((opts: TornOptions) => toPath(tornPoints(opts), true));

export interface WobbleOptions {
  seed: number;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  /** Sideways wander, in user units (default 4% of the length, at least 1.5). */
  amp?: number;
  /** Length of one step (default: the length over 40, at least 2 units). */
  step?: number;
  t?: number;
}

/** A hand-drawn stroke from one point to another: an open path of short straight steps that never runs true. */
function wobbleLineFresh({ seed, x1, y1, x2, y2, amp, step, t = 0 }: WobbleOptions): string {
  const len = Math.hypot(x2 - x1, y2 - y1) || 1;
  const a = amp ?? Math.max(1.5, len * 0.04);
  const n = Math.max(20, Math.round(len / (step ?? Math.max(2, len / 40))));
  const noise = loopNoise(seed, 6, 3);
  const [nx, ny] = [-(y2 - y1) / len, (x2 - x1) / len];
  const pts: Pt[] = [];
  for (let i = 0; i <= n; i++) {
    const f = i / n;
    // Pinned near the ends so strokes still meet what they point at.
    const off = a * noise(f * 6 * 0.999, t) * Math.sin(Math.PI * Math.min(1, f * 1.2 + 0.05));
    pts.push([x1 + (x2 - x1) * f + nx * off, y1 + (y2 - y1) * f + ny * off]);
  }
  return toPath(pts, false);
}

/**
 * A CSS polygon in percentages, to a tenth of a per cent: on a 1280 px box that is within 0.7 px of the exact point,
 * and the pages carry hundreds of these inline (the front page's torn fields were 176 KB of its 273 KB compressed
 * HTML at two decimals). Zero is written bare and the points are joined without spaces, both valid CSS.
 */
const pc = (n: number) => {
  const v = Math.round(n * 10) / 10;
  return v === 0 ? '0' : `${v}%`;
};
const pct = (pts: readonly Pt[]) => `polygon(${pts.map(([x, y]) => `${pc(x)} ${pc(y)}`).join(',')})`;

/**
 * A blob as a CSS `clip-path: polygon(...)` in percentages of the box (centred, filling most of it): for a picture
 * or a colour field cut into a lump.
 */
function polygonCssFresh({ seed, points = 72, roughness = 0.14, spikes = 0.03, t = 0 }: { seed: number; points?: number; roughness?: number; spikes?: number; t?: number }): string {
  const pts = blobPoints({ seed, cx: 50, cy: 50, r: 44, points: Math.max(96, points), roughness, spikes, t });
  return pct(pts);
}

/**
 * A torn sheet as a CSS `clip-path: polygon(...)` in percentages: for a text field, which keeps almost all of its
 * box (the bites are `tear` per cent deep at most) so words are never cut.
 */
function jitterPolygonCssFresh({ seed, tear = 1.6, perSide = 18, t = 0 }: { seed: number; tear?: number; perSide?: number; t?: number }): string {
  return pct(tornPoints({ seed, w: 100, h: 100, tear, perSide: Math.max(15, perSide), t }).map(([x, y]) => [x, y] as const));
}

/*
 * The second pass (owner, 2026-12-17: "way more variety in shapes"): more families than the blob and the torn sheet,
 * each still drawn from straight steps whose positions wander. Every one returns an SVG path in the caller's units, and
 * the `...Css` variants a `clip-path: polygon(...)` in percentages of the box.
 */

/** A lumpy star or starburst: `rays` points whose tips and valleys each wander, edges subdivided so none is straight. */
export function starburstPoints({ seed, cx, cy, r, rays = 14, inner = 0.55, jitter = 0.28, t = 0 }: { seed: number; cx: number; cy: number; r: number; rays?: number; inner?: number; jitter?: number; t?: number }): Pt[] {
  const rnd = rng(seed);
  const noise = loopNoise(seed + 17, 8, 3);
  const corners: Pt[] = [];
  const turn = rnd() * Math.PI * 2;
  for (let i = 0; i < rays * 2; i++) {
    const tip = i % 2 === 0;
    const a = turn + ((i + (rnd() - 0.5) * 0.6) / (rays * 2)) * Math.PI * 2;
    const k = (tip ? 1 : inner) * (1 + (rnd() * 2 - 1) * jitter + 0.06 * noise(i / 2, t));
    corners.push([cx + Math.cos(a) * r * k, cy + Math.sin(a) * r * k]);
  }
  return subdivide(corners, 5, r * 0.025, seed + 3, t);
}
export const starburstPath = memo((o: Parameters<typeof starburstPoints>[0]) => toPath(starburstPoints(o), true));

/** A paint splat: a lumpy body with a few fat fingers thrown out of it. */
export function splatPoints({ seed, cx, cy, r, fingers = 7, t = 0 }: { seed: number; cx: number; cy: number; r: number; fingers?: number; t?: number }): Pt[] {
  const rnd = rng(seed);
  const noise = loopNoise(seed + 5, 10, 3);
  const at = Array.from({ length: fingers }, () => [rnd(), 0.35 + rnd() * 0.9, 0.02 + rnd() * 0.04] as const);
  const n = 160;
  const pts: Pt[] = [];
  for (let i = 0; i < n; i++) {
    const u = i / n;
    let k = 1 + 0.16 * noise(u * 10, t);
    for (const [c, len, wdt] of at) {
      const d = Math.min(Math.abs(u - c), 1 - Math.abs(u - c));
      if (d < wdt) k += len * (1 - d / wdt) ** 0.6;
    }
    const a = u * Math.PI * 2;
    pts.push([cx + Math.cos(a) * r * k, cy + Math.sin(a) * r * k]);
  }
  return pts;
}
export const splatPath = memo((o: Parameters<typeof splatPoints>[0]) => toPath(splatPoints(o), true));

/** A zigzag bolt from (x1,y1) to (x2,y2): `teeth` jags of uneven size, `w` thick, its edges wandering. */
export function boltPoints({ seed, x1, y1, x2, y2, w, teeth = 5 }: { seed: number; x1: number; y1: number; x2: number; y2: number; w: number; teeth?: number }): Pt[] {
  const rnd = rng(seed);
  const len = Math.hypot(x2 - x1, y2 - y1) || 1;
  const [ux, uy] = [(x2 - x1) / len, (y2 - y1) / len];
  const [nx, ny] = [-uy, ux];
  const spine: Pt[] = [[x1, y1]];
  for (let i = 1; i < teeth; i++) {
    const f = (i + (rnd() - 0.5) * 0.5) / teeth;
    const side = (i % 2 ? 1 : -1) * w * (1.2 + rnd() * 1.4);
    spine.push([x1 + ux * len * f + nx * side, y1 + uy * len * f + ny * side]);
  }
  spine.push([x2, y2]);
  const left = spine.map(([x, y], i) => [x + nx * w * (0.3 + 0.7 * Math.sin((Math.PI * i) / (spine.length - 1)) + rnd() * 0.2), y + ny * w * (0.3 + 0.7 * Math.sin((Math.PI * i) / (spine.length - 1)))] as Pt);
  const right = spine.map(([x, y], i) => [x - nx * w * (0.2 + 0.6 * Math.sin((Math.PI * i) / (spine.length - 1))), y - ny * w * (0.2 + 0.6 * Math.sin((Math.PI * i) / (spine.length - 1)) + rnd() * 0.2)] as Pt);
  return subdivide([...left, ...right.reverse()], 5, w * 0.22, seed + 9, 0);
}
export const boltPath = memo((o: Parameters<typeof boltPoints>[0]) => toPath(boltPoints(o), true));

/** A ribbon: a band `w` wide along a wobbling centreline, its two edges torn independently, ends notched. */
export function ribbonPoints({ seed, x1, y1, x2, y2, w, amp, t = 0 }: { seed: number; x1: number; y1: number; x2: number; y2: number; w: number; amp?: number; t?: number }): Pt[] {
  const len = Math.hypot(x2 - x1, y2 - y1) || 1;
  const [ux, uy] = [(x2 - x1) / len, (y2 - y1) / len];
  const [nx, ny] = [-uy, ux];
  const a = amp ?? w * 0.8;
  const c = loopNoise(seed, 5, 2);
  const e1 = loopNoise(seed + 1, 24, 3);
  const e2 = loopNoise(seed + 2, 24, 3);
  const n = Math.max(48, Math.round(len / 6));
  const top: Pt[] = [];
  const bot: Pt[] = [];
  for (let i = 0; i <= n; i++) {
    const f = i / n;
    const mid = a * c(f * 5 * 0.999, t);
    const bx = x1 + ux * len * f + nx * mid;
    const by = y1 + uy * len * f + ny * mid;
    const h1 = (w / 2) * (1 + 0.12 * e1(f * 24 * 0.999, t));
    const h2 = (w / 2) * (1 + 0.12 * e2(f * 24 * 0.999, t));
    top.push([bx + nx * h1, by + ny * h1]);
    bot.push([bx - nx * h2, by - ny * h2]);
  }
  // swallow-tail notches at both ends
  const notch = (p: Pt, q: Pt, inward: number): Pt => [(p[0] + q[0]) / 2 + ux * inward, (p[1] + q[1]) / 2 + uy * inward];
  return [...top, notch(top[n]!, bot[n]!, -w * 0.6), ...bot.reverse(), notch(top[0]!, bot[n]!, w * 0.6)];
}
export const ribbonPath = memo((o: Parameters<typeof ribbonPoints>[0]) => toPath(ribbonPoints(o), true));

/** A scribble: a hand's looping strokes over a box `w` by `h`, as one open path (stroke it). */
function scribblePathFresh({ seed, x, y, w, h, loops = 9 }: { seed: number; x: number; y: number; w: number; h: number; loops?: number }): string {
  const rnd = rng(seed);
  const pts: Pt[] = [];
  const n = loops * 24;
  let px = x + w * 0.1;
  let py = y + h * (0.3 + rnd() * 0.4);
  let a = rnd() * Math.PI * 2;
  for (let i = 0; i < n; i++) {
    a += 0.42 + (rnd() - 0.5) * 0.5;
    px += (w / n) * 0.8 + Math.cos(a) * (w / loops) * 0.22;
    py += Math.sin(a) * (h / 2) * 0.22;
    pts.push([px, py]);
  }
  // fit the hand's path into the box without clamping (a clamp would draw a ruled edge)
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const [x0, x1] = [Math.min(...xs), Math.max(...xs)];
  const [y0, y1] = [Math.min(...ys), Math.max(...ys)];
  return toPath(pts.map(([px2, py2]) => [x + ((px2 - x0) / (x1 - x0 || 1)) * w, y + ((py2 - y0) / (y1 - y0 || 1)) * h] as Pt), false);
}

/** A hand-drawn arrow: a wobbling shaft from (x1,y1) to (x2,y2) and a lumpy head, as one closed outline `w` thick. */
function arrowPathFresh({ seed, x1, y1, x2, y2, w = 6, head = 3.2 }: { seed: number; x1: number; y1: number; x2: number; y2: number; w?: number; head?: number }): string {
  const len = Math.hypot(x2 - x1, y2 - y1) || 1;
  const [ux, uy] = [(x2 - x1) / len, (y2 - y1) / len];
  const [nx, ny] = [-uy, ux];
  const hl = w * head * 1.4;
  const bx = x2 - ux * hl;
  const by = y2 - uy * hl;
  const shaft = ribbonPoints({ seed, x1, y1, x2: bx, y2: by, w, amp: w * 1.2 }).slice(0, -1);
  const n = Math.max(48, Math.round(len / 6));
  const top = shaft.slice(0, n + 1);
  const bot = shaft.slice(n + 2);
  const r = rng(seed + 31);
  const headPts: Pt[] = [
    [bx + nx * w * head * (0.9 + r() * 0.3), by + ny * w * head * (0.9 + r() * 0.3)],
    [x2, y2],
    [bx - nx * w * head * (0.9 + r() * 0.3), by - ny * w * head * (0.9 + r() * 0.3)],
  ];
  return toPath([...top, ...subdivide(headPts, 4, w * 0.35, seed + 2, 0).slice(0, 9), ...bot], true);
}

/** Pieces of tape: a short torn strip `w` by `h`, as a clip-path polygon in percentages (both ends torn hard). */
function tapeCssFresh({ seed }: { seed: number }): string {
  const rnd = rng(seed);
  const pts: Pt[] = [];
  for (let i = 0; i <= 10; i++) pts.push([4 + i * 9.2 + (rnd() - 0.5) * 2, rnd() * 6]);
  for (let i = 0; i <= 8; i++) pts.push([96 + (rnd() - 0.5) * 8, (i / 8) * 100]);
  for (let i = 10; i >= 0; i--) pts.push([4 + i * 9.2 + (rnd() - 0.5) * 2, 94 + rnd() * 6]);
  for (let i = 8; i >= 0; i--) pts.push([4 + (rnd() - 0.5) * 8, (i / 8) * 100]);
  return pct(pts);
}

export const starburstCss = memo((o: { seed: number; rays?: number; inner?: number; jitter?: number }) => pct(starburstPoints({ ...o, cx: 50, cy: 50, r: 50 })));
export const splatCss = memo((o: { seed: number; fingers?: number }) => pct(splatPoints({ ...o, cx: 50, cy: 50, r: 30 })));

/** Breaks each edge of a closed outline into `k` steps that wander by `amp`, so no edge is a ruled line. */
function subdivide(corners: readonly Pt[], k: number, amp: number, seed: number, t: number): Pt[] {
  const noise = loopNoise(seed, corners.length * k, 2);
  const out: Pt[] = [];
  for (let i = 0; i < corners.length; i++) {
    const [ax, ay] = corners[i]!;
    const [bx, by] = corners[(i + 1) % corners.length]!;
    const len = Math.hypot(bx - ax, by - ay) || 1;
    const [nx, ny] = [-(by - ay) / len, (bx - ax) / len];
    for (let j = 0; j < k; j++) {
      const f = j / k;
      const off = j === 0 ? 0 : amp * noise(i * k + j, t);
      out.push([ax + (bx - ax) * f + nx * off, ay + (by - ay) * f + ny * off]);
    }
  }
  return out;
}

export const wobbleLine = memo(wobbleLineFresh);
export const polygonCss = memo(polygonCssFresh);
export const jitterPolygonCss = memo(jitterPolygonCssFresh);
export const scribblePath = memo(scribblePathFresh);
export const arrowPath = memo(arrowPathFresh);
export const tapeCss = memo(tapeCssFresh);
