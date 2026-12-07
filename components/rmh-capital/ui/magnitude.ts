/**
 * Width encodes magnitude: a figure is set from condensed (75%) to expanded (125%) by the order of magnitude of what
 * it counts, over the thirteen decades from $1 to $10 trillion. The printed text is always the real value from the
 * content; only its width comes from here.
 */

/** Decades on the scale: 10^0 to 10^13. */
export const DECADES = 13;

/** 0 to 1: where `n` sits on the log scale. Anything at or below 1 is 0. */
export function magnitudeOf(n: number): number {
  if (!Number.isFinite(n) || n <= 1) return 0;
  return Math.min(1, Math.log10(n) / DECADES);
}

