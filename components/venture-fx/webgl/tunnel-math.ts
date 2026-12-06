/** Pure maths for the hyperspace tunnel (no three.js). Ported from RMH PMC. */

export interface TunnelState {
  /** Scroll progress through the band, 0..1 (from entering the viewport to the stage releasing). */
  progress: number;
  /** Target rush speed 0..1. */
  speed: number;
  /** Streak brightness multiplier 0..1; falls to a faint residue as the closing copy arrives. */
  fade: number;
  /** Closing copy opacity 0..1. */
  copy: number;
}

const smooth = (a: number, b: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/**
 * What the tunnel does at progress `p`: the rush builds from just after the band appears to 62%, holds, eases off
 * from 82% as the streaks fade (66%-90%) and the closing copy comes up (64%-84%). Writes into `out`.
 */
export function tunnelState(p: number, out: TunnelState): TunnelState {
  const q = Math.min(1, Math.max(0, Number.isFinite(p) ? p : 0));
  out.progress = q;
  out.speed = smooth(0.02, 0.62, q) * (1 - 0.85 * smooth(0.82, 1, q));
  out.fade = 1 - 0.93 * smooth(0.66, 0.9, q);
  out.copy = smooth(0.64, 0.84, q);
  return out;
}

export const STREAKS_DESKTOP = 1800;
export const STREAKS_PHONE = 700;

/** Streak count for the device, scaled by `density` (clamped to 0.25..2). */
export function streakCount(phone: boolean, density = 1): number {
  const d = Math.min(2, Math.max(0.25, Number.isFinite(density) ? density : 1));
  return Math.round((phone ? STREAKS_PHONE : STREAKS_DESKTOP) * d);
}
