/**
 * The space every page stands in (docs/design/epoch.md): one sphere of four dimensions, seen from another side on every
 * page. Its surface is made of circles, no two of which meet and every two of which are linked (the Hopf fibration), and
 * a circle seen this way is a circle in space, so an ellipse on the page. `web-rs/crates/ui/src/fibres.rs` draws the same
 * ones for the page as the server sends it.
 */

/** Where a page looks from: its numbers, in this order. */
export const VIEW = [
  /** How far from the poles its two families of circles lie, 0 to π. */ 'outer',
  'inner',
  /** The turn in each of the three planes that hold the fourth direction. */ 'xw',
  'yw',
  'zw',
  /** And how it is tilted after that. */ 'tilt',
  'yaw',
  /** Its size and place, on a page of 1600 by 1000. */ 'size',
  'x',
  'y',
  /** How much of the way round the circles stand. */ 'span',
  /** Where round they stand. A turn of the page moves them along. */ 'phase',
] as const;

/** Circles in the outer family and the inner. */
export const FAMILY = [32, 16] as const;
export const COUNT = FAMILY[0] + FAMILY[1];
/** One ellipse: x, y, its two radii, its turn, and how near it is, 0 to 1. A radius of 0: not to be seen. */
export const PARTS = 6;
/** A circle that goes by the eye is as large as you like. */
export const MOST = 3200;

/** One circle in four is a ribbon, the others are threads. */
export const ribbon = (k: number) => k % 4 === 0;
/** How wide a circle is drawn, on the page of 1600 by 1000. */
export const width = (family: number, wide: boolean, near: number) =>
  wide ? (family === 0 ? 16 + 56 * near : 10 + 40 * near) : 1 + 3 * near;

const TURNS = [0, 2.1, 4.2] as const;

export function ellipses(view: ArrayLike<number>, out: Float64Array = new Float64Array(COUNT * PARTS)): Float64Array {
  const [outer, inner, xw, yw, zw, tilt, yaw, size, cx, cy, span, phase] = Array.from(view) as [
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const [cxw, sxw, cyw, syw, czw, szw] = [xw, yw, zw].flatMap((a) => [Math.cos(a), Math.sin(a)]) as [
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const [ct, st, ca, sa] = [Math.cos(tilt), Math.sin(tilt), Math.cos(yaw), Math.sin(yaw)];
  const p = new Float64Array(9);
  let at = 0;
  for (let family = 0; family < 2; family++) {
    const lat = (family === 0 ? outer : inner) / 2;
    const [cl, sl] = [Math.cos(lat), Math.sin(lat)];
    const many = FAMILY[family]!;
    for (let i = 0; i < many; i++, at += PARTS) {
      const turn = ((phase + (span * i) / many) % 1) * 2 * Math.PI;
      for (let k = 0; k < 3; k++) {
        const t = TURNS[k]!;
        // A point of the circle, turned in four dimensions, seen from the far pole, then tilted.
        let x = cl * Math.cos(t + turn);
        let y = cl * Math.sin(t + turn);
        let z = sl * Math.cos(t);
        let w = sl * Math.sin(t);
        [x, w] = [cxw * x - sxw * w, sxw * x + cxw * w];
        [y, w] = [cyw * y - syw * w, syw * y + cyw * w];
        [z, w] = [czw * z - szw * w, szw * z + czw * w];
        const d = 1 / Math.max(1e-6, 1 - w);
        [x, y, z] = [x * d, y * d, z * d];
        [y, z] = [ct * y - st * z, st * y + ct * z];
        [x, z] = [ca * x + sa * z, ca * z - sa * x];
        p[k * 3] = x;
        p[k * 3 + 1] = y;
        p[k * 3 + 2] = z;
      }
      // The circle through the three.
      const [ax, ay, az] = [p[0]!, p[1]!, p[2]!];
      const [ux, uy, uz] = [p[3]! - ax, p[4]! - ay, p[5]! - az];
      const [vx, vy, vz] = [p[6]! - ax, p[7]! - ay, p[8]! - az];
      const [nx, ny, nz] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
      const nn = nx * nx + ny * ny + nz * nz;
      const [uu, vv] = [ux * ux + uy * uy + uz * uz, vx * vx + vy * vy + vz * vz];
      const far = 1 / (2 * Math.max(1e-12, nn));
      const mx = (vv * (ny * uz - nz * uy) + uu * (vy * nz - vz * ny)) * far;
      const my = (vv * (nz * ux - nx * uz) + uu * (vz * nx - vx * nz)) * far;
      const mz = (vv * (nx * uy - ny * ux) + uu * (vx * ny - vy * nx)) * far;
      const r = Math.sqrt(mx * mx + my * my + mz * mz) * size;
      out[at] = cx + (ax + mx) * size;
      out[at + 1] = cy - (ay + my) * size;
      out[at + 2] = r > MOST || nn < 1e-12 ? 0 : r;
      out[at + 3] = Math.max(1, (r * Math.abs(nz)) / Math.sqrt(Math.max(1e-12, nn)));
      out[at + 4] = -(Math.atan2(ny, nx) + Math.PI / 2);
      out[at + 5] = Math.min(1, Math.max(0, 0.5 + (az + mz) * 0.35));
    }
  }
  return out;
}
