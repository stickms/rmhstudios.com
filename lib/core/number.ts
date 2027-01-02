/** `v` when it is a finite number, else `fallback`. Strings are not parsed. */
export const finiteOr = (v: unknown, fallback = 0): number =>
  typeof v === 'number' && Number.isFinite(v) ? v : fallback;

/** `v` when it is a finite number, else null. */
export const finiteOrNull = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
