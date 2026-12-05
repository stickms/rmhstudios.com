/** Percentage arithmetic, one small function per question people actually ask. */

export const percentOf = (percent: number, of: number): number => (percent / 100) * of;

/** "What percent is `part` of `whole`?" NaN when the whole is zero. */
export const whatPercent = (part: number, whole: number): number => (whole === 0 ? Number.NaN : (part / whole) * 100);

/** Percent change from `from` to `to`; positive is an increase. NaN from zero. */
export const percentChange = (from: number, to: number): number => (from === 0 ? Number.NaN : ((to - from) / Math.abs(from)) * 100);

export const addPercent = (value: number, percent: number): number => value * (1 + percent / 100);
export const takePercent = (value: number, percent: number): number => value * (1 - percent / 100);

/** The number that, with `percent` added, gives `total`. NaN at -100%. */
export const beforePercentAdded = (total: number, percent: number): number =>
  percent === -100 ? Number.NaN : total / (1 + percent / 100);

/** Round for display without binary noise (0.1 + 0.2). */
export const round = (n: number, places = 6): number => (Number.isFinite(n) ? Number(n.toFixed(places)) : n);
