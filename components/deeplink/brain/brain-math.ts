/**
 * Camera and tour arithmetic for the engraved brain (no WebGL here, so it is testable and runs on the server).
 *
 * The stipple (public/deeplink/brain-stipple.bin, built by scripts/deeplink-brain-stipple.mjs) sits in a unit sphere
 * with +y up and the front of the brain at −z. The camera orbits it: azimuth 0 looks from behind (+z), π from the
 * front, π/2 from the right (+x); polar is measured from straight above.
 */
import { REGION_IDS } from '@/lib/deeplink/site';
import type { RegionId } from '@/lib/deeplink/site';

export interface CameraPose {
  azimuth: number;
  polar: number;
  distance: number;
}

/** Where the camera sits for each plate of the tour, in REGION_IDS order. */
export const TOUR_POSES: Readonly<Record<RegionId, CameraPose>> = {
  prefrontal: { azimuth: Math.PI - 0.55, polar: 1.4, distance: 3.1 },
  motor: { azimuth: Math.PI / 2 + 0.45, polar: 0.72, distance: 3.0 },
  somatosensory: { azimuth: Math.PI / 2 - 0.15, polar: 0.68, distance: 3.0 },
  visual: { azimuth: 0.4, polar: 1.35, distance: 3.1 },
  temporal: { azimuth: Math.PI / 2 + 0.1, polar: 1.68, distance: 3.0 },
  hippocampus: { azimuth: Math.PI / 2 + 0.35, polar: 2.1, distance: 3.2 },
  thalamus: { azimuth: Math.PI / 2 - 0.25, polar: 1.25, distance: 3.4 },
  cerebellum: { azimuth: 0.7, polar: 1.95, distance: 3.1 },
};

/** Shortest signed angle from `a` to `b`. */
export function angleDelta(a: number, b: number): number {
  let d = (b - a) % (Math.PI * 2);
  if (d > Math.PI) d -= Math.PI * 2;
  if (d < -Math.PI) d += Math.PI * 2;
  return d;
}

/** Smoothstep, so the camera eases into each plate and holds there. */
const ease = (t: number) => t * t * (3 - 2 * t);

export interface TourState {
  pose: CameraPose;
  /** The region index highlighted before and after the current transition, and how far along it is (0–1). */
  from: number;
  to: number;
  mix: number;
  /** The plate a reader is looking at (nearest). */
  active: number;
}

/**
 * Tour progress (0–1 across all plates) to a camera pose and highlight. Each plate holds for the middle 40% of its
 * share of the scroll and travels to the next in the rest.
 */
export function tourState(progress: number, ids: readonly RegionId[] = REGION_IDS): TourState {
  const n = ids.length;
  const x = Math.min(Math.max(progress, 0), 1) * (n - 1);
  const from = Math.min(Math.floor(x), n - 2);
  const local = x - from;
  const hold = 0.2;
  const t = local <= hold ? 0 : local >= 1 - hold ? 1 : ease((local - hold) / (1 - 2 * hold));
  const a = TOUR_POSES[ids[from]!];
  const b = TOUR_POSES[ids[from + 1]!];
  return {
    pose: {
      azimuth: a.azimuth + angleDelta(a.azimuth, b.azimuth) * t,
      polar: a.polar + (b.polar - a.polar) * t,
      distance: a.distance + (b.distance - a.distance) * t,
    },
    from,
    to: from + 1,
    mix: t,
    active: Math.round(x),
  };
}

export type Mat4 = Float32Array;

/** Camera position for a pose. */
export function eye(p: CameraPose): [number, number, number] {
  const s = Math.sin(p.polar);
  return [p.distance * s * Math.sin(p.azimuth), p.distance * Math.cos(p.polar), p.distance * s * Math.cos(p.azimuth)];
}

/** Column-major perspective × look-at-origin matrix. */
export function viewProjection(p: CameraPose, aspect: number, fovY = 0.62): Mat4 {
  const [ex, ey, ez] = eye(p);
  // Forward (from eye to origin), right, up.
  let fx = -ex, fy = -ey, fz = -ez;
  const fl = Math.hypot(fx, fy, fz) || 1;
  fx /= fl; fy /= fl; fz /= fl;
  // right = f × worldUp(0,1,0)
  let rx = -fz, ry = 0, rz = fx;
  const rl = Math.hypot(rx, ry, rz) || 1;
  rx /= rl; ry /= rl; rz /= rl;
  // up = right × f
  const ux = ry * fz - rz * fy;
  const uy = rz * fx - rx * fz;
  const uz = rx * fy - ry * fx;
  const view = [
    rx, ux, -fx, 0,
    ry, uy, -fy, 0,
    rz, uz, -fz, 0,
    -(rx * ex + ry * ey + rz * ez), -(ux * ex + uy * ey + uz * ez), fx * ex + fy * ey + fz * ez, 1,
  ];
  const near = 0.1;
  const far = 20;
  const fy2 = 1 / Math.tan(fovY / 2);
  const proj = [fy2 / aspect, 0, 0, 0, 0, fy2, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
  const out = new Float32Array(16);
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) {
      let s = 0;
      for (let k = 0; k < 4; k++) s += proj[k * 4 + r]! * view[c * 4 + k]!;
      out[c * 4 + r] = s;
    }
  }
  return out;
}

/** Project a point with a column-major matrix to normalised device coordinates. */
export function project(m: Mat4, x: number, y: number, z: number): [number, number, number] {
  const w = m[3]! * x + m[7]! * y + m[11]! * z + m[15]!;
  return [
    (m[0]! * x + m[4]! * y + m[8]! * z + m[12]!) / w,
    (m[1]! * x + m[5]! * y + m[9]! * z + m[13]!) / w,
    (m[2]! * x + m[6]! * y + m[10]! * z + m[14]!) / w,
  ];
}

/** The alidade's angle on the astrolabe (degrees, 0 at the top, clockwise) for a plate index of `count`. */
export function alidadeAngle(index: number, count: number): number {
  return ((index + 0.5) / count) * 360;
}
