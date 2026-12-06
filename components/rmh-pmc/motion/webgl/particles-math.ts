/** Pure maths for the Operations particle morph (no three.js). */

export const PARTICLES_DESKTOP = 40000;
export const PARTICLES_PHONE = 12000;
/** Pictures are sampled on a grid of this aspect (the posters are 16:9). */
export const PARTICLE_ASPECT = 16 / 9;

export function particleCount(phone: boolean): number {
  return phone ? PARTICLES_PHONE : PARTICLES_DESKTOP;
}

/** Grid columns and rows whose product is within a column of `count` at `aspect`. */
export function particleGrid(count: number, aspect = PARTICLE_ASPECT): { cols: number; rows: number } {
  const rows = Math.max(1, Math.round(Math.sqrt(count / aspect)));
  const cols = Math.max(1, Math.round(rows * aspect));
  return { cols, rows };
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
