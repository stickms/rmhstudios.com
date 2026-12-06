/** Pure maths for the particle disintegration (no three.js). Generalised from RMH PMC. */

export const PARTICLES_DESKTOP = 40000;
export const PARTICLES_PHONE = 12000;

/** Particle budget for the device, scaled by `density` (clamped to 0.25..1.5). */
export function particleCount(phone: boolean, density = 1): number {
  const d = Math.min(1.5, Math.max(0.25, Number.isFinite(density) ? density : 1));
  return Math.round((phone ? PARTICLES_PHONE : PARTICLES_DESKTOP) * d);
}

/** Grid columns and rows whose product is close to `count` at `aspect`. */
export function particleGrid(count: number, aspect = 16 / 9): { cols: number; rows: number } {
  const a = aspect > 0 && Number.isFinite(aspect) ? aspect : 16 / 9;
  const rows = Math.max(1, Math.round(Math.sqrt(Math.max(1, count) / a)));
  const cols = Math.max(1, Math.round(rows * a));
  return { cols, rows };
}

/**
 * The source rectangle that centre-crops a `sw` x `sh` picture to `aspect` (CSS `object-fit: cover` for sampling).
 */
export function coverCrop(sw: number, sh: number, aspect: number): { x: number; y: number; w: number; h: number } {
  let w = sw;
  let h = sh;
  if (sw / sh > aspect) w = sh * aspect;
  else h = sw / aspect;
  return { x: (sw - w) / 2, y: (sh - h) / 2, w, h };
}

/**
 * One colour per particle from RGBA pixels (row-major, one pixel per particle), lifted by `gamma` (< 1 brightens the
 * darks) and `gain`, because particles read dimmer than the pixels they stand for. Returns rgb bytes.
 */
export function sampleColors(pixels: ArrayLike<number>, count: number, gamma = 0.82, gain = 1.18): Uint8Array {
  const out = new Uint8Array(count * 3);
  for (let i = 0; i < count; i++) {
    for (let ch = 0; ch < 3; ch++) {
      const v = (pixels[i * 4 + ch] ?? 0) / 255;
      out[i * 3 + ch] = Math.min(255, Math.round(255 * Math.pow(v, gamma) * gain));
    }
  }
  return out;
}

export interface Morph {
  /** Picture index the particles leave. */
  from: number;
  /** Picture index they arrive at. */
  to: number;
  /** 0 = all of `from`, 1 = all of `to`. */
  mix: number;
}

const smooth = (a: number, b: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/**
 * Where the morph is, given the viewport-centre y and the y of each chapter's centre (top to bottom, in the same
 * space). The picture holds while a chapter is at the centre and changes over the middle 40% of the way to the next
 * chapter. Writes into `out`.
 */
export function morphAt(centers: ArrayLike<number>, y: number, out: Morph): Morph {
  const n = centers.length;
  if (n < 2) {
    out.from = 0;
    out.to = 0;
    out.mix = 0;
    return out;
  }
  let i = 0;
  while (i < n - 2 && y >= centers[i + 1]!) i++;
  const a = centers[i]!;
  const b = centers[i + 1]!;
  const u = b > a ? (y - a) / (b - a) : 0;
  out.from = i;
  out.to = i + 1;
  out.mix = smooth(0.3, 0.7, u);
  return out;
}
