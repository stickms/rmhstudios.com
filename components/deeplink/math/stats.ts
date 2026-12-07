/**
 * The small statistics the write-ups use: means with t intervals, Wilson intervals for accuracies, and the binomial
 * chance threshold (Combrisson & Jerbi 2015, J. Neurosci. Methods 250:126–136).
 */

export const mean = (x: readonly number[]) => (x.length ? x.reduce((a, b) => a + b, 0) / x.length : Number.NaN);

/** Sample standard deviation (n − 1). */
export function sd(x: readonly number[]): number {
  if (x.length < 2) return Number.NaN;
  const m = mean(x);
  return Math.sqrt(x.reduce((a, b) => a + (b - m) ** 2, 0) / (x.length - 1));
}

/** Two-sided 97.5% quantiles of Student's t for 1–30 degrees of freedom. */
const T975 = [
  12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.16, 2.145, 2.131, 2.12, 2.11,
  2.101, 2.093, 2.086, 2.08, 2.074, 2.069, 2.064, 2.06, 2.056, 2.052, 2.048, 2.045, 2.042,
];
export const tCritical95 = (df: number) => (df < 1 ? Number.NaN : df <= 30 ? T975[df - 1]! : 1.96);

/** Mean and 95% t interval. */
export function meanCi95(x: readonly number[]): { mean: number; lo: number; hi: number } {
  const m = mean(x);
  const half = (tCritical95(x.length - 1) * sd(x)) / Math.sqrt(x.length);
  return { mean: m, lo: m - half, hi: m + half };
}

/** Wilson score interval for k successes in n trials. */
export function wilson(k: number, n: number, z = 1.96): { lo: number; hi: number } {
  if (n <= 0) return { lo: 0, hi: 1 };
  const p = k / n;
  const z2 = z * z;
  const centre = (p + z2 / (2 * n)) / (1 + z2 / n);
  const half = (z * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / (1 + z2 / n);
  return { lo: Math.max(0, centre - half), hi: Math.min(1, centre + half) };
}

/** log of n choose k. */
function logChoose(n: number, k: number): number {
  let s = 0;
  for (let i = 1; i <= k; i++) s += Math.log(n - k + i) - Math.log(i);
  return s;
}

/** P(X ≥ k) for X ~ Binomial(n, p). */
export function binomialUpperTail(k: number, n: number, p: number): number {
  if (k <= 0) return 1;
  if (k > n) return 0;
  let s = 0;
  for (let i = k; i <= n; i++) s += Math.exp(logChoose(n, i) + i * Math.log(p) + (n - i) * Math.log(1 - p));
  return Math.min(1, s);
}

/**
 * The smallest accuracy a classifier must reach on `n` independent test trials of `classes` balanced classes before
 * it beats chance at level `alpha`: the least k with P(X ≥ k) ≤ alpha under p = 1/classes, as a fraction of n.
 */
export function chanceThreshold(n: number, classes: number, alpha = 0.05): number {
  const p = 1 / classes;
  for (let k = Math.ceil(n * p); k <= n; k++) if (binomialUpperTail(k, n, p) <= alpha) return k / n;
  return 1;
}

/** Coefficient of determination for one variable: 1 − SSres / SStot. */
export function rSquared(truth: ArrayLike<number>, estimate: ArrayLike<number>): number {
  let m = 0;
  for (let i = 0; i < truth.length; i++) m += truth[i]!;
  m /= truth.length;
  let res = 0;
  let tot = 0;
  for (let i = 0; i < truth.length; i++) {
    res += (truth[i]! - estimate[i]!) ** 2;
    tot += (truth[i]! - m) ** 2;
  }
  return tot > 0 ? 1 - res / tot : Number.NaN;
}
