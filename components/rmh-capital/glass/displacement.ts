/**
 * The displacement map a glass control refracts through, and the key its filter is cached by. Pure: no DOM, so the
 * server, the tests and the client all get the same numbers.
 *
 * Adapted from shuding/liquid-glass (MIT, (c) 2025 Shu Ding; glass/LICENSE-liquid-glass.md): a rounded-rect signed
 * distance field sampled once per device pixel, the offset written into the red (x) and green (y) channels around
 * 128, read back by `feDisplacementMap` (xChannelSelector R, yChannelSelector G). Changed here: the offset is not a
 * whole-surface lens but an edge-only bezel with a convex squircle profile, z = (1 - (1 - t)^4)^(1/4), so the bend
 * follows the surface's slope. It is strongest at the rim and exactly zero on the flat top, so a label never moves.
 * The offset points inward along the field's normal: the rim magnifies what is just inside it, the way a lens edge does.
 * Per-corner radii (the rail flag is square at one end) and edge-only bars (a 16px band along one long side) are ours.
 */

/** Corner radii in CSS px, physical order: top-left, top-right, bottom-right, bottom-left. */
export type Radii = readonly [number, number, number, number];

/** Which edges bend. `all` is a rounded rectangle; `top` or `bottom` is one long edge of a bar. */
export type BezelEdges = 'all' | 'top' | 'bottom';

export interface BezelMapInput {
  /** Element size in CSS px. */
  width: number;
  height: number;
  /** One radius, or four (physical order). Clamped to half the shorter side. */
  radius: number | Radii;
  /** Width of the bending band in CSS px. */
  bezel: number;
  /** Device pixels per CSS px (capped at 2 by the caller). */
  dpr?: number;
  edges?: BezelEdges;
  /** Offset per unit of slope (the research's 0.35). The magnitude is clamped to 1 whatever this is. */
  strength?: number;
}

export interface BezelMap {
  /** Size in map pixels (CSS px times dpr). */
  width: number;
  height: number;
  /** RGBA, row-major, ImageData-compatible. */
  data: Uint8ClampedArray;
}

/** A bar's map does not depend on its length: it is this many map pixels wide and stretched by `feImage`. */
export const BAR_MAP_WIDTH = 4;

/** Signed distance to a rounded rectangle centred on the origin (negative inside). y grows downward. */
export function sdRoundRect(px: number, py: number, hw: number, hh: number, r: Radii): number {
  const cr = px > 0 ? (py > 0 ? r[2] : r[1]) : py > 0 ? r[3] : r[0];
  const qx = Math.abs(px) - hw + cr;
  const qy = Math.abs(py) - hh + cr;
  return Math.min(Math.max(qx, qy), 0) + Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) - cr;
}

/** The surface slope of the convex squircle at t (0 at the rim, 1 where the flat top begins). Infinite at t = 0. */
export function squircleSlope(t: number): number {
  const u = 1 - t;
  return (u * u * u) / Math.pow(Math.max(1e-6, 1 - u * u * u * u), 0.75);
}

function normRadii(radius: number | Radii, w: number, h: number): Radii {
  const max = Math.min(w, h) / 2;
  const c = (v: number) => Math.max(0, Math.min(max, v));
  if (typeof radius === 'number') {
    const v = c(radius);
    return [v, v, v, v];
  }
  return [c(radius[0]), c(radius[1]), c(radius[2]), c(radius[3])];
}

const enc = (v: number) => Math.round(128 + Math.max(-1, Math.min(1, v)) * 127);

/**
 * Sample the map. Outside the bezel (and outside the shape) every pixel is the neutral (128, 128): no shift. Inside it
 * the offset magnitude is min(1, strength * slope), at most 127 from neutral in each channel and in length.
 */
export function bezelMap(input: BezelMapInput): BezelMap {
  const { width: w, height: h, bezel, dpr = 1, edges = 'all', strength = 0.35 } = input;
  const bar = edges !== 'all';
  const W = bar ? BAR_MAP_WIDTH : Math.max(1, Math.round(w * dpr));
  const H = Math.max(1, Math.round(h * dpr));
  const data = new Uint8ClampedArray(W * H * 4);
  const r = normRadii(input.radius, w, h);
  const hw = w / 2;
  const hh = h / 2;
  const band = Math.max(0.5, Math.min(bezel, Math.min(w, h) / 2));
  const e = 0.25;
  for (let j = 0; j < H; j++) {
    const y = (j + 0.5) / dpr - hh;
    for (let i = 0; i < W; i++) {
      let dx = 0;
      let dy = 0;
      if (bar) {
        // Distance to the one bending edge; the normal is vertical.
        const dist = edges === 'bottom' ? hh - y : y + hh;
        if (dist > 0 && dist < band) {
          const m = Math.min(1, strength * squircleSlope(dist / band));
          dy = edges === 'bottom' ? -m : m;
        }
      } else {
        const x = (i + 0.5) / dpr - hw;
        const dist = -sdRoundRect(x, y, hw, hh, r);
        if (dist > 0 && dist < band) {
          const nx = sdRoundRect(x + e, y, hw, hh, r) - sdRoundRect(x - e, y, hw, hh, r);
          const ny = sdRoundRect(x, y + e, hw, hh, r) - sdRoundRect(x, y - e, hw, hh, r);
          const nl = Math.hypot(nx, ny);
          if (nl > 0) {
            const m = Math.min(1, strength * squircleSlope(dist / band));
            dx = (-nx / nl) * m;
            dy = (-ny / nl) * m;
          }
        }
      }
      const k = (j * W + i) * 4;
      data[k] = dx === 0 ? 128 : enc(dx);
      data[k + 1] = dy === 0 ? 128 : enc(dy);
      data[k + 2] = 128;
      data[k + 3] = 255;
    }
  }
  return { width: W, height: H, data };
}

/** The generator's parameters for one kind of control. */
export interface GlassPresetSpec {
  /** Bezel in CSS px for an element of height h. */
  bezel: (h: number) => number;
  /** feDisplacementMap scale (the largest shift is half of it, in CSS px). */
  scale: number;
  /** feGaussianBlur stdDeviation inside the filter. */
  frost: number;
  saturate: number;
  /** Extra scale per channel for chromatic aberration; 0 is off (it triples the filter's cost). */
  aberration: number;
  /** Size buckets in CSS px, rounded up; 0 means the size does not enter the key. */
  bucketW: number;
  bucketH: number;
  edges: BezelEdges;
  /** Lower runs first when the live-filter budget is short. */
  priority: number;
}

export type GlassPreset = 'control' | 'cta-hero' | 'chip' | 'flag' | 'bar-top' | 'bar-bottom';

const controlBezel = (h: number) => Math.min(14, 0.3 * h);

export const GLASS_PRESETS: Record<GlassPreset, GlassPresetSpec> = {
  // 44 to 48px circles and pills: rail Back and Forward, Menu, solid and line CTAs.
  control: {
    bezel: controlBezel,
    scale: 38,
    frost: 2.5,
    saturate: 1.5,
    aberration: 0,
    bucketW: 2,
    bucketH: 2,
    edges: 'all',
    priority: 1,
  },
  // The single largest CTA in a view: the same, with a faint colour fringe at the rim.
  'cta-hero': {
    bezel: controlBezel,
    scale: 38,
    frost: 2.5,
    saturate: 1.5,
    aberration: 0.06,
    bucketW: 2,
    bucketH: 2,
    edges: 'all',
    priority: 2,
  },
  chip: {
    bezel: () => 10,
    scale: 26,
    frost: 2,
    saturate: 1.5,
    aberration: 0,
    bucketW: 2,
    bucketH: 2,
    edges: 'all',
    priority: 3,
  },
  // The rail's readout pill: its text changes as the tape moves, so its width is bucketed coarsely.
  flag: {
    bezel: () => 8,
    scale: 18,
    frost: 1.5,
    saturate: 1.4,
    aberration: 0,
    bucketW: 8,
    bucketH: 2,
    edges: 'all',
    priority: 1,
  },
  // The top bar bends along its lower edge, the rail along its upper edge. Length never enters the key.
  'bar-top': {
    bezel: () => 16,
    scale: 30,
    frost: 6,
    saturate: 1.4,
    aberration: 0,
    bucketW: 0,
    bucketH: 2,
    edges: 'bottom',
    priority: 0,
  },
  'bar-bottom': {
    bezel: () => 16,
    scale: 30,
    frost: 6,
    saturate: 1.4,
    aberration: 0,
    bucketW: 0,
    bucketH: 2,
    edges: 'top',
    priority: 0,
  },
};

/** Round a size up to its bucket (so the filter always covers the element). */
export function bucket(v: number, step: number): number {
  if (step <= 0) return 0;
  return Math.max(step, Math.ceil(v / step - 1e-9) * step);
}

/**
 * The cache key of a filter: the preset, the bucketed size, the radii (whole px) and the pixel ratio. Two controls of
 * the same kind within a bucket share one filter. Safe as an element id suffix (letters, digits and dashes).
 */
export function glassKey(w: number, h: number, r: number | Radii, preset: GlassPreset, dpr = 1): string {
  const p = GLASS_PRESETS[preset];
  const bw = bucket(w, p.bucketW);
  const bh = bucket(h, p.bucketH);
  const max = Math.min(bw || h, bh) / 2;
  const rr = (typeof r === 'number' ? [r, r, r, r] : r).map((v) => Math.round(Math.max(0, Math.min(max, v))));
  const radii = p.edges === 'all' ? (rr.every((v) => v === rr[0]) ? `${rr[0]}` : rr.join('-')) : '0';
  const d = Math.round(Math.min(2, Math.max(1, dpr)) * 4) / 4;
  return `${preset}-${bw}x${bh}-r${radii}-d${String(d).replace('.', 'p')}`;
}
