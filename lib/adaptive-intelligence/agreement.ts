/**
 * The three senses of "two runs agree", as pure functions over spike lists (the Method page's bench).
 *
 * - bit-exact: every spike is the same, to the last bit of its time.
 * - spike-time: each reference spike has a candidate spike of the same neuron within `COINCIDENCE_MS`; the share that
 *   do is reported and must reach `SPIKE_TIME_SHARE`.
 * - statistical: the mean rate (within 30 %, about the spread that seeds alone give a network this size) and the mean CV of the ISIs (within 0.1) match. The
 *   tolerances are fixed before the run, as the page says they must be.
 */
import { mulberry32 } from '@/lib/core/rng';
import type { Raster } from './neuro';

export const COINCIDENCE_MS = 1;
export const SPIKE_TIME_SHARE = 0.95;
export const RATE_TOLERANCE = 0.3;
export const CV_TOLERANCE = 0.1;

export type Spike = readonly [number, number];

/** Shift every spike time by a seeded uniform offset in [-jitter, +jitter] ms, clamped to the run. Sorted by time. */
export function jitterSpikes(spikes: readonly Spike[], jitter: number, T: number, seed = 91): Spike[] {
  if (jitter <= 0) return spikes.map((s) => [s[0], s[1]] as const);
  const rand = mulberry32(seed);
  return spikes
    .map(([t, i]) => [Math.min(T, Math.max(0, t + (rand() * 2 - 1) * jitter)), i] as const)
    .sort((a, b) => a[0] - b[0]);
}

export function bitExact(a: readonly Spike[], b: readonly Spike[]): boolean {
  if (a.length !== b.length) return false;
  for (let k = 0; k < a.length; k++) if (a[k]![0] !== b[k]![0] || a[k]![1] !== b[k]![1]) return false;
  return true;
}

/** For each candidate spike, whether a reference spike of the same neuron lies within the window. */
export function coincidence(ref: readonly Spike[], cand: readonly Spike[], windowMs = COINCIDENCE_MS) {
  const byNeuron = new Map<number, number[]>();
  for (const [t, i] of ref) (byNeuron.get(i) ?? byNeuron.set(i, []).get(i)!).push(t);
  for (const ts of byNeuron.values()) ts.sort((x, y) => x - y);
  const near = (ts: number[] | undefined, t: number) => {
    if (!ts) return false;
    let lo = 0;
    let hi = ts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (ts[mid]! < t) lo = mid + 1;
      else hi = mid;
    }
    return Math.abs(ts[lo]! - t) <= windowMs || (lo > 0 && Math.abs(ts[lo - 1]! - t) <= windowMs);
  };
  const matched = cand.map(([t, i]) => near(byNeuron.get(i), t));
  const candBy = new Map<number, number[]>();
  for (const [t, i] of cand) (candBy.get(i) ?? candBy.set(i, []).get(i)!).push(t);
  for (const ts of candBy.values()) ts.sort((x, y) => x - y);
  let refHit = 0;
  for (const [t, i] of ref) if (near(candBy.get(i), t)) refHit++;
  return { matched, share: ref.length ? refHit / ref.length : 1 };
}

/** Mean rate (Hz, second half of the run) and mean CV of the ISIs of a spike list, as `brunelRaster` reports them. */
export function summary(spikes: readonly Spike[], n: number, T: number): { rate: number; cv: number } {
  const half = T / 2;
  const late = spikes.filter(([t]) => t >= half);
  const rate = late.length / n / (half / 1000);
  const by = new Map<number, number[]>();
  for (const [t, i] of late) (by.get(i) ?? by.set(i, []).get(i)!).push(t);
  const cvs: number[] = [];
  for (const ts of by.values()) {
    if (ts.length < 4) continue;
    ts.sort((x, y) => x - y);
    const d = ts.slice(1).map((x, k) => x - ts[k]!);
    const mean = d.reduce((s, v) => s + v, 0) / d.length;
    const v = d.reduce((s, x) => s + (x - mean) ** 2, 0) / d.length;
    cvs.push(Math.sqrt(v) / mean);
  }
  return { rate, cv: cvs.length ? cvs.reduce((s, v) => s + v, 0) / cvs.length : NaN };
}

export interface Verdicts {
  bit: boolean;
  spike: { share: number; ok: boolean; matched: boolean[] };
  stat: { ok: boolean; refRate: number; candRate: number; refCv: number; candCv: number };
}

export function judge(ref: Raster, cand: readonly Spike[]): Verdicts {
  const c = coincidence(ref.spikes, cand);
  const r = summary(ref.spikes, ref.n, ref.T);
  const s = summary(cand, ref.n, ref.T);
  const rateOk = r.rate > 0 ? Math.abs(s.rate - r.rate) / r.rate <= RATE_TOLERANCE : s.rate === 0;
  const cvOk = Number.isFinite(r.cv) && Number.isFinite(s.cv) && Math.abs(s.cv - r.cv) <= CV_TOLERANCE;
  return {
    bit: bitExact(ref.spikes, cand),
    spike: { share: c.share, ok: c.share >= SPIKE_TIME_SHARE, matched: c.matched },
    stat: { ok: rateOk && cvOk, refRate: r.rate, candRate: s.rate, refCv: r.cv, candCv: s.cv },
  };
}
