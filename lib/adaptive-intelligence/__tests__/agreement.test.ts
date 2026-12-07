import { describe, expect, it } from 'vitest';
import { BRUNEL_MINI, brunelRaster } from '../neuro';
import { bitExact, coincidence, jitterSpikes, judge } from '../agreement';

const ref = brunelRaster(BRUNEL_MINI);

describe('the three senses of agreement', () => {
  it('a copy of a run is bit-exact and agrees in every other sense', () => {
    const v = judge(ref, ref.spikes);
    expect(v.bit).toBe(true);
    expect(v.spike.share).toBe(1);
    expect(v.spike.ok).toBe(true);
    expect(v.stat.ok).toBe(true);
  });

  it('a run at half the step is not bit-exact and its spike times drift, yet its statistics agree', () => {
    const half = brunelRaster({ ...BRUNEL_MINI, dt: BRUNEL_MINI.dt / 2 });
    const v = judge(ref, half.spikes);
    expect(v.bit).toBe(false);
    expect(v.spike.ok).toBe(false);
    expect(v.stat.ok).toBe(true);
  });

  it('another seed of the same network agrees statistically and in no spike', () => {
    const v = judge(ref, brunelRaster({ ...BRUNEL_MINI, seed: 2001 }).spikes);
    expect(v.bit).toBe(false);
    expect(v.spike.share).toBeLessThan(0.1);
    expect(v.stat.ok).toBe(true);
  });

  it('jitter is seeded, bounded and sorted', () => {
    const a = jitterSpikes(ref.spikes, 2, ref.T);
    const b = jitterSpikes(ref.spikes, 2, ref.T);
    expect(bitExact(a, b)).toBe(true);
    expect(bitExact(a, ref.spikes)).toBe(false);
    for (let k = 1; k < a.length; k++) expect(a[k]![0]).toBeGreaterThanOrEqual(a[k - 1]![0]);
    expect(jitterSpikes(ref.spikes, 0, ref.T)).toEqual(ref.spikes);
  });

  it('a jitter inside the window keeps spike-time agreement, one far outside breaks it', () => {
    expect(coincidence(ref.spikes, jitterSpikes(ref.spikes, 0.4, ref.T)).share).toBeGreaterThan(0.95);
    expect(coincidence(ref.spikes, jitterSpikes(ref.spikes, 5, ref.T)).share).toBeLessThan(0.5);
  });
});
