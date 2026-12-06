/**
 * The genie warp's arithmetic, kept pure so it can be tested without a DOM.
 *
 * The element is cut into `n` horizontal slices. `q` is how far it is "in the bottle": 0 = flat and whole, 1 = sucked
 * entirely into a point beyond its bottom edge (`from: 'bottom'`, entering from below) or beyond its top edge
 * (`from: 'top'`, leaving at the top). As `q` rises the edges nearest the target pinch and slide first, so the outline
 * curves like the macOS genie. Slices share their edges, so they always tile without gaps.
 *
 * Coordinates are CSS px in the element's own box, y down from its top.
 */
import { clamp01 } from '@/lib/core/math';

export interface GenieOptions {
  /** Element height and width, px. */
  height: number;
  width: number;
  /** Which edge the bottle is beyond. */
  from: 'bottom' | 'top';
  /** Where across the element the bottle neck sits, 0..1 (0.5 = centre). */
  originX?: number;
  /** Width of the neck as a fraction of the element's width. */
  neck?: number;
  /** How far beyond the edge the bottle is, as a fraction of the height. */
  reach?: number;
}

export interface GenieSlice {
  /** CSS translate, px. */
  tx: number;
  ty: number;
  /** CSS scale. */
  sx: number;
  sy: number;
  /** The slice's top edge in the untransformed element, px: use it as the transform origin's y (x is 50%). */
  originY: number;
  /** Clip band of the untransformed element, as fractions of the height. */
  top: number;
  bottom: number;
  /** Opacity, so the last sliver vanishes instead of hanging as a line. */
  alpha: number;
}

const smooth01 = (x: number) => {
  const t = clamp01(x);
  return t * t * (3 - 2 * t);
};

/** How far an edge at height fraction `t` (0 = far from the bottle, 1 = at its mouth) has slid toward the bottle. */
export function slideAt(t: number, q: number): number {
  return smooth01(q * 1.6 - (1 - t) * 0.6);
}

/** How far the slice at height fraction `t` has pinched toward the neck. Leads the slide, so the sides curve first. */
export function pinchAt(t: number, q: number): number {
  return smooth01(q * 2.2 - (1 - t) * 1.2);
}

/** y of the edge at fraction `t` for a bottle below the element (the `from: 'bottom'` frame). */
function edgeBottom(t: number, q: number, h: number, target: number): number {
  return t * h + (target - t * h) * slideAt(t, q);
}

/** Lays out `n` slices for warp amount `q`. Writes into and returns `out` (grown as needed). */
export function genieSlices(n: number, q: number, o: GenieOptions, out: GenieSlice[] = []): GenieSlice[] {
  const count = Math.max(1, Math.floor(n));
  const h = Math.max(1, o.height);
  const w = Math.max(1, o.width);
  const neck = o.neck ?? 0.08;
  const reach = o.reach ?? 0.6;
  const originX = o.originX ?? 0.5;
  const amount = clamp01(Number.isFinite(q) ? q : 0);
  const target = h * (1 + reach);
  const alpha = 1 - smooth01((amount - 0.86) / 0.14);
  // In the 'top' frame, flip the element over: edge fraction t maps to 1 - t, and y to h - y.
  const flip = o.from === 'top';
  const edge = (t: number) => (flip ? h - edgeBottom(1 - t, amount, h, target) : edgeBottom(t, amount, h, target));
  out.length = count;
  for (let i = 0; i < count; i++) {
    const t0 = i / count;
    const t1 = (i + 1) / count;
    const e0 = edge(t0);
    const e1 = edge(t1);
    const tm = (t0 + t1) / 2;
    const p = pinchAt(flip ? 1 - tm : tm, amount);
    const s = out[i] ?? { tx: 0, ty: 0, sx: 1, sy: 1, originY: 0, top: 0, bottom: 1, alpha: 1 };
    s.top = t0;
    s.bottom = t1;
    s.originY = t0 * h;
    s.ty = e0 - t0 * h;
    s.sy = Math.max(0, (e1 - e0) / ((t1 - t0) * h));
    s.sx = 1 + (neck - 1) * p;
    s.tx = (originX - 0.5) * w * p;
    s.alpha = alpha;
    out[i] = s;
  }
  return out;
}

/** The CSS transform for a slice (origin: `50% ${originY}px`). */
export function sliceTransform(s: GenieSlice): string {
  return `translate(${s.tx.toFixed(2)}px, ${s.ty.toFixed(2)}px) scale(${s.sx.toFixed(4)}, ${s.sy.toFixed(4)})`;
}
