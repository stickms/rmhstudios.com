/**
 * Information transfer rate (Wolpaw et al. 2002, Clinical Neurophysiology 113:767–791).
 *
 *   B = log2 N + P log2 P + (1 − P) log2((1 − P) / (N − 1))   bits per selection
 *
 * It assumes every one of the N targets is equally likely, that accuracy P is the same for every target and every
 * selection, and that errors fall evenly on the N − 1 wrong targets. Real interfaces break all three (Yuan et al.
 * 2013, J. Neural Eng. 10:026014), which is why the co-scientist reports the assumptions next to the number.
 */

/** Bits per selection. 0 at or below chance (P ≤ 1/N), where the formula stops describing information. */
export function wolpawBits(n: number, p: number): number {
  if (!Number.isFinite(n) || !Number.isFinite(p) || n < 2) return 0;
  if (p <= 1 / n) return 0;
  if (p >= 1) return Math.log2(n);
  return Math.log2(n) + p * Math.log2(p) + (1 - p) * Math.log2((1 - p) / (n - 1));
}

/** Bits per minute, given the time one selection takes, pauses between selections included. */
export function bitsPerMinute(n: number, p: number, secondsPerSelection: number): number {
  if (!(secondsPerSelection > 0)) return 0;
  return (wolpawBits(n, p) * 60) / secondsPerSelection;
}

/** Chance accuracy for N equally likely targets. */
export const chanceAccuracy = (n: number) => (n >= 1 ? 1 / n : 0);

/** Fitts index of difficulty, Shannon formulation (MacKenzie 1992): log2(D / W + 1) bits. */
export function fittsIndex(distance: number, width: number): number {
  if (!(width > 0) || !(distance >= 0)) return 0;
  return Math.log2(distance / width + 1);
}
