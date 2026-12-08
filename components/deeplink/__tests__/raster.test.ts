import { describe, expect, it } from 'vitest';
import { REFRACTORY_S, fieldStats, spikeField } from '../math/raster';

describe('the front page’s synthetic recording', () => {
  const field = spikeField(7);
  const stats = fieldStats(field);

  it('is deterministic for a seed and differs between seeds', () => {
    expect(Array.from(spikeField(7).times[3]!.slice(0, 5))).toEqual(Array.from(field.times[3]!.slice(0, 5)));
    expect(Array.from(spikeField(8).times[3]!.slice(0, 5))).not.toEqual(Array.from(field.times[3]!.slice(0, 5)));
  });
  it('has 64 channels of ascending spike times inside the recording', () => {
    expect(field.times).toHaveLength(64);
    for (const ch of field.times) {
      for (let i = 1; i < ch.length; i++) expect(ch[i]!).toBeGreaterThan(ch[i - 1]!);
      if (ch.length) expect(ch.at(-1)!).toBeLessThan(field.seconds + 0.02);
    }
  });
  it('respects the refractory period on every channel', () => {
    expect(stats.minIsiS).toBeGreaterThanOrEqual(REFRACTORY_S - 1e-6);
  });
  it('has cortical-array rates: a few to a dozen hertz on average, a long tail across channels', () => {
    expect(stats.meanRateHz).toBeGreaterThan(3);
    expect(stats.meanRateHz).toBeLessThan(16);
    const rates = field.times.map((c) => c.length / field.seconds).sort((a, b) => a - b);
    expect(rates.at(-1)! / rates[0]!).toBeGreaterThan(10);
  });
  it('is over-dispersed: population counts vary more than Poisson (Fano above 1)', () => {
    expect(stats.fano).toBeGreaterThan(1.5);
  });
});
