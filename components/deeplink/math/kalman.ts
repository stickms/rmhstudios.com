/**
 * A velocity Kalman filter decoder in the form of Wu et al. 2006 (Neural Computation 18:80–118), fitted by least
 * squares, and the synthetic population it is tested on.
 *
 *   state        x_t = A x_{t−1} + w_t,   w_t ~ N(0, W)      (2-D cursor velocity)
 *   observation  y_t = H x_t + q_t,       q_t ~ N(0, Q)      (binned spike counts, mean-subtracted)
 *
 * Q is kept diagonal here, a common simplification, so the update can be written in information form with only 2 × 2
 * inverses:  P_t = ((A P A^T + W)^{-1} + H^T Q^{-1} H)^{-1},  x_t = x_t^− + P_t H^T Q^{-1} (y_t − H x_t^−).
 *
 * The population is a cartoon of motor cortex for figures and simulations, and is labelled simulated wherever it is
 * drawn: cosine-tuned units (Georgopoulos et al. 1986) with Poisson spike counts, driven by centre-out reaches with
 * minimum-jerk velocity profiles. Nothing here is fitted to recorded data.
 */
import { mulberry32 } from '@/lib/core/rng';
import { gaussian } from './signal';
import { meanCi95, rSquared } from './stats';

type M2 = [number, number, number, number]; // row-major a b / c d

const inv2 = ([a, b, c, d]: M2): M2 => {
  const det = a * d - b * c || 1e-12;
  return [d / det, -b / det, -c / det, a / det];
};
const mul2 = (p: M2, q: M2): M2 => [
  p[0] * q[0] + p[1] * q[2],
  p[0] * q[1] + p[1] * q[3],
  p[2] * q[0] + p[3] * q[2],
  p[2] * q[1] + p[3] * q[3],
];
const add2 = (p: M2, q: M2): M2 => [p[0] + q[0], p[1] + q[1], p[2] + q[2], p[3] + q[3]];
const tr2 = ([a, b, c, d]: M2): M2 => [a, c, b, d];

export interface Unit {
  baseline: number; // Hz
  depth: number; // Hz per unit speed
  pd: number; // preferred direction, radians
}

export interface Session {
  vx: Float64Array;
  vy: Float64Array;
  /** Counts, unit-major: counts[u * T + t]. */
  counts: Float64Array;
  units: number;
  bins: number;
}

/** Knuth's Poisson sampler; fine for the small means of 100 ms bins. */
function poisson(rand: () => number, lambda: number): number {
  const l = Math.exp(-lambda);
  let k = 0;
  let p = 1;
  do {
    k++;
    p *= rand();
  } while (p > l);
  return k - 1;
}

/** Centre-out reaches: 1 s minimum-jerk out, 0.4 s hold, repeated; peak speed 1 (arbitrary units). */
export function reachVelocities(rand: () => number, bins: number, dt: number): { vx: Float64Array; vy: Float64Array } {
  const vx = new Float64Array(bins);
  const vy = new Float64Array(bins);
  const reach = Math.round(1 / dt);
  const hold = Math.round(0.4 / dt);
  let t = 0;
  while (t < bins) {
    const dir = (Math.floor(rand() * 8) * Math.PI) / 4;
    for (let k = 0; k < reach && t < bins; k++, t++) {
      const s = (k + 0.5) / reach;
      // Minimum-jerk speed profile 30s^2(1-s)^2, normalised so its peak (at s = 1/2) is 1.
      const speed = 16 * s * s * (1 - s) * (1 - s);
      vx[t] = speed * Math.cos(dir);
      vy[t] = speed * Math.sin(dir);
    }
    t += hold;
  }
  return { vx, vy };
}

export function randomUnits(rand: () => number, n: number): Unit[] {
  return Array.from({ length: n }, () => ({
    baseline: 8 + 22 * rand(),
    depth: 6 + 14 * rand(),
    pd: 2 * Math.PI * rand(),
  }));
}

export function simulateSession(rand: () => number, units: readonly Unit[], bins: number, dt: number): Session {
  const { vx, vy } = reachVelocities(rand, bins, dt);
  const counts = new Float64Array(units.length * bins);
  units.forEach((u, i) => {
    const cx = Math.cos(u.pd);
    const cy = Math.sin(u.pd);
    for (let t = 0; t < bins; t++) {
      const rate = Math.max(0, u.baseline + u.depth * (vx[t]! * cx + vy[t]! * cy));
      counts[i * bins + t] = poisson(rand, rate * dt);
    }
  });
  return { vx, vy, counts, units: units.length, bins };
}

export interface KalmanDecoder {
  A: M2;
  W: M2;
  /** units × 2, row-major. */
  H: Float64Array;
  /** Diagonal of Q. */
  q: Float64Array;
  mu: Float64Array;
}

/** Least-squares fit of A, W, H, Q (diagonal) on bins [from, to) of a session. */
export function fitKalman(s: Session, from = 0, to = s.bins): KalmanDecoder {
  const T = to - from;
  const C = s.units;
  const mu = new Float64Array(C);
  for (let i = 0; i < C; i++) {
    let m = 0;
    for (let t = from; t < to; t++) m += s.counts[i * s.bins + t]!;
    mu[i] = m / T;
  }
  // X X^T
  let sxx = 0, sxy = 0, syy = 0;
  for (let t = from; t < to; t++) {
    sxx += s.vx[t]! ** 2;
    sxy += s.vx[t]! * s.vy[t]!;
    syy += s.vy[t]! ** 2;
  }
  const xxInv = inv2([sxx, sxy, sxy, syy]);
  const H = new Float64Array(C * 2);
  const q = new Float64Array(C);
  for (let i = 0; i < C; i++) {
    let a = 0, b = 0;
    for (let t = from; t < to; t++) {
      const y = s.counts[i * s.bins + t]! - mu[i]!;
      a += y * s.vx[t]!;
      b += y * s.vy[t]!;
    }
    const h0 = a * xxInv[0] + b * xxInv[2];
    const h1 = a * xxInv[1] + b * xxInv[3];
    H[i * 2] = h0;
    H[i * 2 + 1] = h1;
    let r = 0;
    for (let t = from; t < to; t++) {
      const e = s.counts[i * s.bins + t]! - mu[i]! - h0 * s.vx[t]! - h1 * s.vy[t]!;
      r += e * e;
    }
    q[i] = Math.max(r / T, 1e-3);
  }
  // A = X2 X1^T (X1 X1^T)^-1
  let p00 = 0, p01 = 0, p10 = 0, p11 = 0, c00 = 0, c01 = 0, c11 = 0;
  for (let t = from + 1; t < to; t++) {
    const x0 = s.vx[t - 1]!, y0 = s.vy[t - 1]!, x1 = s.vx[t]!, y1 = s.vy[t]!;
    p00 += x1 * x0; p01 += x1 * y0; p10 += y1 * x0; p11 += y1 * y0;
    c00 += x0 * x0; c01 += x0 * y0; c11 += y0 * y0;
  }
  const A = mul2([p00, p01, p10, p11], inv2([c00, c01, c01, c11]));
  let w00 = 0, w01 = 0, w11 = 0;
  for (let t = from + 1; t < to; t++) {
    const ex = s.vx[t]! - A[0] * s.vx[t - 1]! - A[1] * s.vy[t - 1]!;
    const ey = s.vy[t]! - A[2] * s.vx[t - 1]! - A[3] * s.vy[t - 1]!;
    w00 += ex * ex; w01 += ex * ey; w11 += ey * ey;
  }
  const n = Math.max(1, T - 1);
  return { A, W: [w00 / n, w01 / n, w01 / n, w11 / n], H, q, mu };
}

/** Decode bins [from, to) of a session, starting from rest. */
export function decodeKalman(d: KalmanDecoder, s: Session, from = 0, to = s.bins): { vx: Float64Array; vy: Float64Array } {
  const C = s.units;
  // S = H^T Q^-1 H, constant.
  let s00 = 0, s01 = 0, s11 = 0;
  for (let i = 0; i < C; i++) {
    const h0 = d.H[i * 2]!, h1 = d.H[i * 2 + 1]!, qi = d.q[i]!;
    s00 += (h0 * h0) / qi; s01 += (h0 * h1) / qi; s11 += (h1 * h1) / qi;
  }
  const S: M2 = [s00, s01, s01, s11];
  const At = tr2(d.A);
  let P: M2 = d.W;
  let x0 = 0, x1 = 0;
  const vx = new Float64Array(to - from);
  const vy = new Float64Array(to - from);
  for (let t = from; t < to; t++) {
    // Predict.
    const px = d.A[0] * x0 + d.A[1] * x1;
    const py = d.A[2] * x0 + d.A[3] * x1;
    const Pm = add2(mul2(mul2(d.A, P), At), d.W);
    // Update, information form.
    P = inv2(add2(inv2(Pm), S));
    let b0 = 0, b1 = 0;
    for (let i = 0; i < C; i++) {
      const h0 = d.H[i * 2]!, h1 = d.H[i * 2 + 1]!;
      const innov = (s.counts[i * s.bins + t]! - d.mu[i]! - h0 * px - h1 * py) / d.q[i]!;
      b0 += h0 * innov;
      b1 += h1 * innov;
    }
    x0 = px + P[0] * b0 + P[1] * b1;
    x1 = py + P[2] * b0 + P[3] * b1;
    vx[t - from] = x0;
    vy[t - from] = x1;
  }
  return { vx, vy };
}

/** Mean R² of the two velocity components over bins [from, to). */
export function velocityR2(s: Session, est: { vx: Float64Array; vy: Float64Array }, from: number, to: number): number {
  return (rSquared(s.vx.subarray(from, to), est.vx) + rSquared(s.vy.subarray(from, to), est.vy)) / 2;
}

/* ── the decoder-design figure and the instrument ─────────────────────────── */

export interface DemoResult {
  truth: Float64Array;
  decoded: Float64Array;
  r2: number;
  dt: number;
}

/** One simulated session: fit on the first 3 minutes, decode the next minute, report R² and the x-velocity trace. */
export function kalmanDemo(seed: number, units = 32, dt = 0.1): DemoResult {
  const rand = mulberry32(seed);
  const pop = randomUnits(rand, units);
  const train = Math.round(180 / dt);
  const test = Math.round(60 / dt);
  const s = simulateSession(rand, pop, train + test, dt);
  const dec = fitKalman(s, 0, train);
  const est = decodeKalman(dec, s, train, train + test);
  return { truth: s.vx.slice(train, train + test), decoded: est.vx, r2: velocityR2(s, est, train, train + test), dt };
}

/* ── the worked example: drift and daily recalibration ───────────────────── */

export interface DriftProtocol {
  days: number;
  units: number;
  seeds: number;
  dt: number;
  /** Minutes of calibration data at the start of each day; evaluation uses the same length after it. */
  minutes: number;
  /** Day-to-day random walk of each unit's preferred direction, degrees (s.d.). */
  pdDriftDeg: number;
  /** Probability that a recorded unit is replaced by a new one overnight. */
  turnover: number;
}

export const DRIFT_PROTOCOL: DriftProtocol = {
  days: 10,
  units: 24,
  seeds: 5,
  dt: 0.1,
  minutes: 1.5,
  pdDriftDeg: 12,
  turnover: 0.08,
};

export interface DriftResult {
  protocol: DriftProtocol;
  /** Per day: mean and 95% t interval over seeds. */
  fixed: { mean: number; lo: number; hi: number }[];
  recalibrated: { mean: number; lo: number; hi: number }[];
  /** Last day, recalibrated − fixed, paired over seeds. */
  lastDayGain: { mean: number; lo: number; hi: number };
}

/**
 * The co-scientist's worked example. Day 1: fit a Kalman decoder on the calibration block. Every day: the units drift
 * (preferred directions random-walk, some units are replaced), a fresh session is simulated, and the day's evaluation
 * block is decoded twice, by the day-1 decoder (fixed) and by a decoder refitted on that day's calibration block
 * (recalibrated). Calibration and evaluation blocks never overlap.
 */
export function driftExperiment(p: DriftProtocol = DRIFT_PROTOCOL, firstSeed = 1): DriftResult {
  const fixed: number[][] = Array.from({ length: p.days }, () => []);
  const recal: number[][] = Array.from({ length: p.days }, () => []);
  const half = Math.round((p.minutes * 60) / p.dt);
  for (let k = 0; k < p.seeds; k++) {
    const rand = mulberry32(firstSeed + k * 7919);
    const gauss = gaussian(rand);
    let pop = randomUnits(rand, p.units);
    let day1: KalmanDecoder | null = null;
    for (let d = 0; d < p.days; d++) {
      if (d > 0) {
        pop = pop.map((u) =>
          rand() < p.turnover ? randomUnits(rand, 1)[0]! : { ...u, pd: u.pd + (gauss() * p.pdDriftDeg * Math.PI) / 180 },
        );
      }
      const s = simulateSession(rand, pop, 2 * half, p.dt);
      const today = fitKalman(s, 0, half);
      day1 ??= today;
      fixed[d]!.push(velocityR2(s, decodeKalman(day1, s, half, 2 * half), half, 2 * half));
      recal[d]!.push(velocityR2(s, decodeKalman(today, s, half, 2 * half), half, 2 * half));
    }
  }
  const last = p.days - 1;
  return {
    protocol: p,
    fixed: fixed.map(meanCi95),
    recalibrated: recal.map(meanCi95),
    lastDayGain: meanCi95(recal[last]!.map((r, i) => r - fixed[last]![i]!)),
  };
}

let cached: DriftResult | null = null;
/** The default experiment, computed once per process (it is deterministic). */
export function defaultDriftResult(): DriftResult {
  cached ??= driftExperiment();
  return cached;
}
