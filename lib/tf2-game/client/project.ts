/** World points on the screen, as `GetVectorInHudSpace` places a HUD panel over something in the world. */

import { angleVectors, type Vec3 } from '../core/vec';

export interface ViewFrustum {
  eye: Vec3;
  angles: Vec3;
  /** Vertical field of view in degrees, and width / height. */
  vfov: number;
  aspect: number;
}

/** Where `p` is on screen, 0…1 across and down (outside that when it is off screen); null behind the eye. */
export function projectPoint(v: ViewFrustum, p: Vec3): { x: number; y: number } | null {
  const f = { x: 0, y: 0, z: 0 };
  const r = { x: 0, y: 0, z: 0 };
  const u = { x: 0, y: 0, z: 0 };
  angleVectors(v.angles, f, r, u);
  const d = { x: p.x - v.eye.x, y: p.y - v.eye.y, z: p.z - v.eye.z };
  const depth = d.x * f.x + d.y * f.y + d.z * f.z;
  if (depth <= 1) return null;
  const t = Math.tan((v.vfov * Math.PI) / 360) * depth;
  const right = d.x * r.x + d.y * r.y + d.z * r.z;
  const up = d.x * u.x + d.y * u.y + d.z * u.z;
  return { x: 0.5 + right / (2 * t * v.aspect), y: 0.5 - up / (2 * t) };
}

/** `AddMedicCaller( this, 5.0, … )`. */
export const CALLER_SECONDS = 5;

/** Where a victim's damage number starts: over the hull, a little higher when he is further away. */
export function numberOrigin(victim: Vec3, me: Vec3): Vec3 {
  const d2 = (victim.x - me.x) ** 2 + (victim.y - me.y) ** 2 + (victim.z - me.z) ** 2;
  return { x: victim.x, y: victim.y, z: victim.z + 82 + Math.trunc(1 + 15 * Math.min(1, d2 / 40000)) };
}
