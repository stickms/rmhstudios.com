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
export const blobPath = (opts: BlobOptions) => toPath(blobPoints(opts), true);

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
export const tornRectPath = (opts: TornOptions) => toPath(tornPoints(opts), true);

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
export function wobbleLine({ seed, x1, y1, x2, y2, amp, step, t = 0 }: WobbleOptions): string {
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

const pct = (pts: readonly Pt[]) => `polygon(${pts.map(([x, y]) => `${round(x)}% ${round(y)}%`).join(', ')})`;

/**
 * A blob as a CSS `clip-path: polygon(...)` in percentages of the box (centred, filling most of it): for a picture
 * or a colour field cut into a lump.
 */
export function polygonCss({ seed, points = 72, roughness = 0.14, spikes = 0.03, t = 0 }: { seed: number; points?: number; roughness?: number; spikes?: number; t?: number }): string {
  const pts = blobPoints({ seed, cx: 50, cy: 50, r: 44, points: Math.max(96, points), roughness, spikes, t });
  return pct(pts);
}

/**
 * A torn sheet as a CSS `clip-path: polygon(...)` in percentages: for a text field, which keeps almost all of its
 * box (the bites are `tear` per cent deep at most) so words are never cut.
 */
export function jitterPolygonCss({ seed, tear = 1.6, perSide = 18, t = 0 }: { seed: number; tear?: number; perSide?: number; t?: number }): string {
  return pct(tornPoints({ seed, w: 100, h: 100, tear, perSide: Math.max(15, perSide), t }).map(([x, y]) => [x, y] as const));
}
