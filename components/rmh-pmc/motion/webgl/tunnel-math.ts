/** Pure maths for the closing hyperspace tunnel (no three.js). */

export interface TunnelState {
  /** Scroll progress through the band, 0..1 (from entering the viewport to the stage releasing). */
  progress: number;
  /** Target rush speed 0..1. */
  speed: number;
  /** Streak brightness multiplier 0..1; falls to a faint residue as the closing line arrives. */
  fade: number;
  /** Closing line and call to action opacity 0..1. */
  copy: number;
}

const smooth = (a: number, b: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/**
 * What the tunnel does at progress `p`: the rush builds from just after the band appears to 62%, holds, eases off
 * from 82% as the streaks fade to black (66%-90%) and the closing line comes up (64%-84%). Writes into `out`.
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

export function streakCount(phone: boolean): number {
  return phone ? STREAKS_PHONE : STREAKS_DESKTOP;
}
