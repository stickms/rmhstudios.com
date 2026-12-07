// @vitest-environment node
/**
 * The numbers the site prints are computed by these functions, so they are checked against values worked by hand.
 * A wrong formula here is a wrong claim on a public page.
 */
import { describe, expect, it } from 'vitest';
import { bitsPerMinute, chanceAccuracy, fittsIndex, wolpawBits } from '../math/itr';
import { aliasFrequency, medianNoise, quantisationSnrDb, satisfiesNyquist, snrDbFromAmplitude, syntheticTrace, thermalNoiseVrms, thresholdCrossings } from '../math/signal';
import { chanceThreshold, meanCi95, rSquared, wilson } from '../math/stats';
import { DRIFT_PROTOCOL, driftExperiment, kalmanDemo } from '../math/kalman';

describe('information transfer rate (Wolpaw et al. 2002)', () => {
  it('matches hand-worked values', () => {
    // log2 36 + 0.9 log2 0.9 + 0.1 log2(0.1/35)
    expect(wolpawBits(36, 0.9)).toBeCloseTo(4.188, 3);
    expect(wolpawBits(2, 0.9)).toBeCloseTo(0.531, 3);
    expect(wolpawBits(8, 1)).toBeCloseTo(3, 10);
  });
  it('is zero at and below chance', () => {
    expect(wolpawBits(4, 0.25)).toBe(0);
    expect(wolpawBits(4, 0.1)).toBe(0);
    expect(chanceAccuracy(4)).toBe(0.25);
  });
  it('scales to bits per minute by selection time', () => {
    expect(bitsPerMinute(2, 1, 1)).toBeCloseTo(60, 10);
    expect(bitsPerMinute(36, 0.9, 6)).toBeCloseTo(wolpawBits(36, 0.9) * 10, 10);
  });
  it('computes the Shannon form of Fitts’ index', () => {
    expect(fittsIndex(7, 1)).toBeCloseTo(3, 10);
  });
});

describe('signals', () => {
  it('applies the Nyquist condition and folds aliases', () => {
    expect(satisfiesNyquist(30_000, 7_000)).toBe(true);
    expect(satisfiesNyquist(12_000, 9_000)).toBe(false);
    expect(aliasFrequency(9_000, 12_000)).toBeCloseTo(3_000, 6);
    expect(aliasFrequency(2_000, 12_000)).toBeCloseTo(2_000, 6);
  });
  it('gives the Johnson–Nyquist noise of 100 kΩ at 310 K over 10 kHz as about 4.14 µV', () => {
    expect(thermalNoiseVrms(100e3, 310, 10e3) * 1e6).toBeCloseTo(4.14, 2);
  });
  it('converts amplitude ratios and converter bits to decibels', () => {
    expect(snrDbFromAmplitude(10, 1)).toBeCloseTo(20, 10);
    expect(quantisationSnrDb(16)).toBeCloseTo(98.08, 2);
  });
  it('recovers the planted noise level and spikes from the synthetic trace', () => {
    const tr = syntheticTrace(11);
    const sigma = medianNoise(tr.samples);
    expect(sigma).toBeGreaterThan(9);
    expect(sigma).toBeLessThan(12);
    const found = thresholdCrossings(tr.samples, -4 * sigma, 30);
    expect(found.length).toBeGreaterThan(0);
    expect(found.length).toBeLessThanOrEqual(tr.spikes.length + 2);
  });
});

describe('statistics', () => {
  it('computes the Wilson interval', () => {
    const w = wilson(80, 100);
    expect(w.lo).toBeCloseTo(0.711, 3);
    expect(w.hi).toBeCloseTo(0.867, 3);
  });
  it('gives binomial chance thresholds above 1/classes for finite test sets', () => {
    expect(chanceThreshold(40, 2)).toBeCloseTo(0.65, 2);
    expect(chanceThreshold(100, 2)).toBeCloseTo(0.59, 2);
    expect(chanceThreshold(1000, 2)).toBeLessThan(0.53);
    expect(chanceThreshold(1000, 2)).toBeGreaterThan(0.5);
  });
  it('computes R² and a t interval', () => {
    expect(rSquared([1, 2, 3], [1, 2, 3])).toBe(1);
    expect(rSquared([1, 2, 3], [2, 2, 2])).toBeCloseTo(0, 10);
    const ci = meanCi95([1, 2, 3]);
    expect(ci.mean).toBe(2);
    expect(ci.lo).toBeLessThan(2);
    expect(ci.hi).toBeGreaterThan(2);
  });
});

describe('the worked example', () => {
  it('fits a decoder that decodes held-out velocity', () => {
    const r2 = kalmanDemo(3).r2;
    expect(r2).toBeGreaterThan(0.5);
    expect(r2).toBeLessThan(0.95);
  });
  it('shows drift degrading a fixed decoder and recalibration holding up (small protocol)', () => {
    const r = driftExperiment({ ...DRIFT_PROTOCOL, days: 4, seeds: 3 });
    expect(r.fixed).toHaveLength(4);
    expect(r.fixed[0]!.mean).toBeCloseTo(r.recalibrated[0]!.mean, 10);
    expect(r.recalibrated[3]!.mean).toBeGreaterThan(r.fixed[3]!.mean);
  });
});
