/**
 * Acquisition physics used by the signal-quality audit and the instrument page. Every function is a textbook formula;
 * nothing here is fitted to data.
 */
import { mulberry32 } from '@/lib/core/rng';

/** Boltzmann's constant, J/K (exact since the 2019 SI redefinition). */
export const BOLTZMANN = 1.380649e-23;

/** Nyquist–Shannon: a band-limited signal with highest frequency `fMax` is recoverable when `fs > 2 fMax`. */
export const satisfiesNyquist = (fs: number, fMax: number) => fs > 2 * fMax;

/** The frequency a sinusoid at `f` appears at after sampling at `fs` (folded into [0, fs/2]). */
export function aliasFrequency(f: number, fs: number): number {
  if (!(fs > 0)) return Number.NaN;
  return Math.abs(f - fs * Math.round(f / fs));
}

/** Johnson–Nyquist thermal noise of a resistance, V rms: sqrt(4 k T R Δf). */
export function thermalNoiseVrms(resistanceOhm: number, temperatureK: number, bandwidthHz: number): number {
  if (resistanceOhm < 0 || temperatureK < 0 || bandwidthHz < 0) return Number.NaN;
  return Math.sqrt(4 * BOLTZMANN * temperatureK * resistanceOhm * bandwidthHz);
}

/** SNR in decibels from amplitudes (rms or peak, as long as both are the same kind): 20 log10(As / An). */
export const snrDbFromAmplitude = (signal: number, noise: number) => 20 * Math.log10(signal / noise);

/** SNR in decibels from powers: 10 log10(Ps / Pn). */
export const snrDbFromPower = (signal: number, noise: number) => 10 * Math.log10(signal / noise);

/** Ideal quantisation SNR of an N-bit converter for a full-scale sine: 6.02 N + 1.76 dB. */
export const quantisationSnrDb = (bits: number) => 6.02 * bits + 1.76;

/** Robust noise estimate for spike detection (Quiroga et al. 2004): σ = median(|x|) / 0.6745. */
export function medianNoise(x: ArrayLike<number>): number {
  const a = Array.from(x, (v) => Math.abs(v)).sort((p, q) => p - q);
  if (a.length === 0) return 0;
  const m = a.length >> 1;
  const median = a.length % 2 ? a[m]! : (a[m - 1]! + a[m]!) / 2;
  return median / 0.6745;
}

/** Root mean square. */
export function rms(x: ArrayLike<number>): number {
  let s = 0;
  for (let i = 0; i < x.length; i++) s += x[i]! * x[i]!;
  return x.length ? Math.sqrt(s / x.length) : 0;
}

/** Standard normal draws from a seeded uniform generator (Box–Muller). */
export function gaussian(rand: () => number): () => number {
  let spare: number | null = null;
  return () => {
    if (spare !== null) {
      const s = spare;
      spare = null;
      return s;
    }
    const u = Math.max(rand(), 1e-12);
    const v = rand();
    const r = Math.sqrt(-2 * Math.log(u));
    spare = r * Math.sin(2 * Math.PI * v);
    return r * Math.cos(2 * Math.PI * v);
  };
}

export interface SyntheticTrace {
  /** Microvolts, one per sample. */
  samples: Float64Array;
  /** Sample indices where a unit fired (ground truth). */
  spikes: number[];
  fs: number;
}

/**
 * A synthetic extracellular trace for figures: Gaussian background noise plus two units with biphasic waveforms
 * (a difference of Gaussians), fired as Poisson processes with a 2 ms refractory period. It is a cartoon of the
 * spike band, labelled as simulated wherever it is drawn.
 */
export function syntheticTrace(seed: number, durationS = 0.25, fs = 30_000, noiseUv = 10): SyntheticTrace {
  const rand = mulberry32(seed);
  const gauss = gaussian(rand);
  const n = Math.round(durationS * fs);
  const samples = new Float64Array(n);
  for (let i = 0; i < n; i++) samples[i] = noiseUv * gauss();
  const units = [
    { rate: 28, trough: -95, peak: 32 },
    { rate: 16, trough: -62, peak: 40 },
  ];
  const spikes: number[] = [];
  const refractory = Math.round(0.002 * fs);
  for (const u of units) {
    let t = 0;
    let last = -refractory;
    while (true) {
      t += -Math.log(Math.max(rand(), 1e-12)) / u.rate;
      const i = Math.round(t * fs);
      if (i >= n - 60) break;
      if (i - last < refractory) continue;
      last = i;
      spikes.push(i);
      for (let k = -15; k < 45; k++) {
        const ms = k / (fs / 1000);
        const w = u.trough * Math.exp(-((ms - 0.15) ** 2) / (2 * 0.12 ** 2)) + u.peak * Math.exp(-((ms - 0.55) ** 2) / (2 * 0.25 ** 2));
        if (i + k >= 0 && i + k < n) samples[i + k]! += w;
      }
    }
  }
  spikes.sort((a, b) => a - b);
  return { samples, spikes, fs };
}

/** Negative threshold crossings at `multiple` × noise, with a dead time so one spike counts once. */
export function thresholdCrossings(x: ArrayLike<number>, threshold: number, deadSamples: number): number[] {
  const out: number[] = [];
  let last = -Infinity;
  for (let i = 1; i < x.length; i++) {
    if (x[i]! < threshold && x[i - 1]! >= threshold && i - last >= deadSamples) {
      out.push(i);
      last = i;
    }
  }
  return out;
}
