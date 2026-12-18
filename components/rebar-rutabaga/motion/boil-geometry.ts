/**
 * What the page and the boil worker (boil.worker.ts) share: a boiling shape, how it is painted, and the messages.
 * Shapes are drawn in the user box of the SVG they replace (`view`, 100 by 100 unless given), with a margin round it
 * for an outline that bites outward.
 */
import { blobPath, tornPoints, wobbleLine } from '@/lib/rebar-rutabaga/organic';

export interface BoilShape {
  kind?: 'blob';
  seed: number;
  r: number;
  rough: number;
  spikes: number;
  /** Boil speed: the shape at clock `s` is the blob at `t = s * speed`. */
  speed: number;
  /** Points round the outline (the blob's default when left out). */
  points?: number;
}

/** A wobbling line, whose amplitude the page can raise (`bend`, from the scroll). */
export interface LineShape {
  kind: 'line';
  seed: number;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  amp: number;
  step: number;
  speed: number;
}

/**
 * A polygon that eases back and forth between two outlines, as a CSS `clip-path` animation between two `polygon()`s
 * does (`ease-in-out`, `alternate`, infinite). Points are flat x, y pairs in per cent of the box, the same count in
 * each. `start` is how far into its run the CSS animation was when the worker took over, in seconds.
 */
export interface MorphShape {
  kind: 'morph';
  a: number[];
  b: number[];
  period: number;
  start: number;
}

/**
 * Torn sheets laid in one user box (Private Dining's table tops seen from above): each is `tornPoints` at
 * `t = clock * speed + phase`, moved to `x`, `y`. Each table is its own subpath, so each gets its own stroke.
 */
export interface TablesShape {
  kind: 'tables';
  speed: number;
  tables: { seed: number; x: number; y: number; w: number; h: number; tear: number; perSide: number; phase: number }[];
}

export type AnyShape = BoilShape | LineShape | MorphShape | TablesShape;

export interface BoilSpec {
  shape: AnyShape;
  /** The user box, as the SVG's viewBox width and height (default 100 by 100). */
  view?: [number, number];
  /** The user box's top left corner, as the SVG's viewBox min-x and min-y (default 0, 0). */
  origin?: [number, number];
  /** User units of margin round the user box, inside the canvas. */
  margin: number;
  /** The colour inside the outline, or 'none'. */
  fill: string;
  /** Redraws a second on its own schedule; without it the item takes turns with the page's other blobs. */
  fps?: number;
  /** A paper scan laid over the colour inside the outline, blended as the SVG blends it. */
  paper?: { url: string; op: 'screen' | 'multiply' | 'source-over'; fit?: 'cover' };
  /** An outline stroke in CSS pixels (the SVG's `vector-effect: non-scaling-stroke`), or in user units with `user`. */
  stroke?: { color: string; px: number; cap?: CanvasLineCap; user?: boolean };
  /** Still shapes drawn under the outline, as earlier siblings in the SVG are. */
  under?: { d: string; fill: string; alpha: number }[];
  /** Still shapes drawn over the blob, as later siblings in the SVG are. */
  extras?: { d: string; fill: string; alpha: number }[];
}

export const boilPath = (s: AnyShape, clock: number, bend = 0) =>
  s.kind === 'tables'
    ? tablesPath(s, clock)
    : s.kind === 'line'
    ? wobbleLine({ seed: s.seed, x1: s.x1, y1: s.y1, x2: s.x2, y2: s.y2, amp: s.amp + bend, step: s.step, t: clock * s.speed })
    : s.kind === 'morph'
      ? morphPath(s, clock)
      : blobPath({ seed: s.seed, cx: 50, cy: 50, r: s.r, roughness: s.rough, spikes: s.spikes, points: s.points, t: clock * s.speed });

function tablesPath(s: TablesShape, clock: number): string {
  let d = '';
  for (const tb of s.tables) {
    const pts = tornPoints({ seed: tb.seed, w: tb.w, h: tb.h, tear: tb.tear, perSide: tb.perSide, t: clock * s.speed + tb.phase });
    pts.forEach(([x, y], i) => (d += `${i ? 'L' : 'M'}${(x + tb.x).toFixed(2)} ${(y + tb.y).toFixed(2)}`));
    d += 'Z';
  }
  return d;
}

/** CSS `ease-in-out`, cubic-bezier(0.42, 0, 0.58, 1), at progress `x`. */
export function easeInOut(x: number): number {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  // solve bx(t) = x for t (Newton, then bisection if it strays), then return by(t)
  const bx = (t: number) => 3 * 0.42 * (1 - t) ** 2 * t + 3 * 0.58 * (1 - t) * t * t + t ** 3;
  const by = (t: number) => 3 * (1 - t) * t * t + t ** 3;
  let t = x;
  for (let i = 0; i < 6; i++) {
    const d = (bx(t + 1e-5) - bx(t - 1e-5)) / 2e-5;
    if (Math.abs(d) < 1e-6) break;
    t -= (bx(t) - x) / d;
  }
  if (!(t >= 0 && t <= 1) || Math.abs(bx(t) - x) > 1e-4) {
    let lo = 0;
    let hi = 1;
    for (let i = 0; i < 30; i++) {
      t = (lo + hi) / 2;
      if (bx(t) < x) lo = t;
      else hi = t;
    }
  }
  return by(t);
}

/** Where an infinite `alternate` animation of `period` seconds is at `sec`, eased: 0 at the first outline, 1 at the second. */
export function morphAt(period: number, sec: number): number {
  const u = (((sec / period) % 2) + 2) % 2;
  return easeInOut(u <= 1 ? u : 2 - u);
}

function morphPath(s: MorphShape, clock: number): string {
  const k = morphAt(s.period, s.start + clock);
  let d = '';
  for (let i = 0; i + 1 < s.a.length; i += 2) {
    const x = s.a[i]! + (s.b[i]! - s.a[i]!) * k;
    const y = s.a[i + 1]! + (s.b[i + 1]! - s.a[i + 1]!) * k;
    d += `${i ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`;
  }
  return d + 'Z';
}

/** The points of a CSS `polygon()` in per cent, as flat x, y pairs; null for anything else. */
export function polygonPoints(css: string): number[] | null {
  const m = /polygon\(([^)]*)\)/.exec(css);
  if (!m) return null;
  const out: number[] = [];
  for (const pair of m[1]!.split(',')) {
    const [x, y] = pair.trim().split(/\s+/);
    // a length of zero may be written bare (`0`), and the organic outlines do write it so
    const pct = (v: string | undefined) => (v?.endsWith('%') || /^-?0$/.test(v ?? '') ? parseFloat(v!) : NaN);
    const px = pct(x);
    const py = pct(y);
    if (Number.isNaN(px) || Number.isNaN(py)) return null;
    out.push(px, py);
  }
  return out;
}

/** The farthest a blob's outline reaches past its 100-unit box, plus a stroke's width, in user units. */
export function boilMargin(s: BoilShape, stroke = 0): number {
  return Math.max(6, Math.ceil(s.r * (1 + s.rough * 1.6 + s.spikes) - 50 + stroke + 1));
}

export type ToBoil =
  | { type: 'add'; id: number; canvas: OffscreenCanvas; spec: BoilSpec }
  | { type: 'remove'; id: number }
  /** The canvas bitmap's size, and bitmap pixels per CSS pixel (for stroke widths). */
  | { type: 'size'; id: number; w: number; h: number; scale: number }
  | { type: 'show'; id: number; on: boolean }
  /** The page's live parameter for a shape (a line's bend); the worker redraws at once. */
  | { type: 'param'; id: number; bend: number }
  /** New colours, when a state such as focus recolours the SVG. */
  | { type: 'paint'; id: number; fill: string; stroke?: string }
  /** A new spec for the same canvas, when the page changes what the shape is (Private Dining's seating mode). */
  | { type: 'spec'; id: number; spec: BoilSpec }
  | { type: 'run' }
  | { type: 'stop' };

export type FromBoil = { type: 'drawn'; id: number };
