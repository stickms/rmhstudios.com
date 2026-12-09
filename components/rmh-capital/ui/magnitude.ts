/**
 * Where an amount sits on the Deals axis, over the thirteen decades from $1 to $10 trillion. It places a dot on a
 * scale; it does not set a figure's width (every figure is one width).
 */

/** Decades on the scale: 10^0 to 10^13. */
export const DECADES = 13;

/** 0 to 1: where `n` sits on the log scale. Anything at or below 1 is 0. */
export function magnitudeOf(n: number): number {
  if (!Number.isFinite(n) || n <= 1) return 0;
  return Math.min(1, Math.log10(n) / DECADES);
}

