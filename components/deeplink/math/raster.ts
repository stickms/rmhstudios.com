/**
 * A synthetic multichannel recording as spike times, for the front page's strip chart. Every number is a statistic of
 * real extracellular data, drawn from a seeded generator, so the chart is the same on every visit and says so:
 *
 *  - Each channel has its own mean rate, drawn log-normal (median 6 Hz, a long tail to 40 Hz), because rates across a
 *    cortical array span more than an order of magnitude.
 *  - Spikes arrive as an inhomogeneous Poisson process whose rate is modulated by slow population rhythms, one shared
 *    by the whole array and one per shank of four neighbouring channels. That makes the counts over-dispersed (a Fano
 *    factor above 1) and puts the correlated bursts across neighbouring channels you see in a real raster.
 *  - A unit never fires twice inside its 2 ms refractory period.
 *  - Some spikes come in short bursts (two or three spikes 3 to 8 ms apart).
 *
 * It is a picture of the kind of data the instrument works on, not a recording of anyone.
 */
import { mulberry32 } from '@/lib/core/rng';
import { gaussian } from './signal';

export interface SpikeField {
  channels: number;
  seconds: number;
  /** Spike times in seconds, ascending, one array per channel. */
  times: Float32Array[];
}

export const REFRACTORY_S = 0.002;

export function spikeField(seed: number, channels = 64, seconds = 30): SpikeField {
  const rand = mulberry32(seed);
  const gauss = gaussian(rand);
  const shanks = Math.ceil(channels / 4);
  const rhythm = (f: number, phase: number, depth: number) => (t: number) => Math.exp(depth * Math.sin(2 * Math.PI * f * t + phase));
  const shared = [rhythm(0.37, rand() * 6.28, 0.5), rhythm(1.9, rand() * 6.28, 0.3)];
  const perShank = Array.from({ length: shanks }, () => rhythm(0.6 + rand() * 2.2, rand() * 6.28, 0.45));
  const times: Float32Array[] = [];
  for (let ch = 0; ch < channels; ch++) {
    const base = Math.min(40, Math.max(0.8, 6 * Math.exp(0.85 * gauss())));
    const shank = perShank[Math.floor(ch / 4)]!;
    const gain = (t: number) => shared[0]!(t) * shared[1]!(t) * shank(t);
    const peak = base * Math.exp(0.5 + 0.3 + 0.45) * 0.8;
    const out: number[] = [];
    let t = 0;
    let last = -1;
    // Thinning: candidates at the ceiling rate, kept with probability rate(t) / ceiling.
    for (;;) {
      t += -Math.log(Math.max(rand(), 1e-12)) / peak;
      if (t >= seconds) break;
      if (rand() > Math.min(1, (base * gain(t)) / peak)) continue;
      if (t - last < REFRACTORY_S) continue;
      out.push(t);
      last = t;
      if (rand() < 0.05) {
        const extra = 1 + Math.floor(rand() * 2);
        for (let k = 0; k < extra; k++) {
          const nt = last + 0.003 + rand() * 0.005;
          if (nt < seconds) {
            out.push(nt);
            last = nt;
          }
        }
      }
    }
    times.push(Float32Array.from(out));
  }
  return { channels, seconds, times };
}

/** Summary statistics, for the figure's caption and for the tests. */
export function fieldStats(f: SpikeField, binS = 0.1) {
  let total = 0;
  let minIsi = Infinity;
  const bins = Math.floor(f.seconds / binS);
  const counts = new Float64Array(bins);
  for (const ch of f.times) {
    total += ch.length;
    for (let i = 0; i < ch.length; i++) {
      const b = Math.floor(ch[i]! / binS);
      if (b < bins) counts[b]! += 1;
      if (i > 0) minIsi = Math.min(minIsi, ch[i]! - ch[i - 1]!);
    }
  }
  const mean = counts.reduce((a, b) => a + b, 0) / bins;
  const variance = counts.reduce((a, b) => a + (b - mean) ** 2, 0) / bins;
  return { total, meanRateHz: total / f.channels / f.seconds, minIsiS: minIsi, fano: variance / mean };
}
