// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { BRUNEL_MINI, brunelRaster, hhDtStudy, hhRun, lifRate, lifTrace } from '../neuro';
import { COMPUTE_DEFAULTS, RUNGS, estimateCompute, formatSi, rungEstimate } from '../compute';
import { MODEL_IDS, isModelId } from '../models';
import { SIMULATION_IDS, isSimulationId } from '../simulations';
import { aiSitemapRoutes } from '../sitemap';

describe('LIF', () => {
  it('has no rate below rheobase and the numeric spike count matches the closed form above it', () => {
    expect(lifRate(0.4)).toBe(0);
    for (const I of [0.6, 0.9, 1.4]) {
      const counted = lifTrace(I, 1000, 0.1).spikes.length;
      expect(Math.abs(counted - lifRate(I))).toBeLessThanOrEqual(1.5);
    }
  });
});

describe('Hodgkin-Huxley dt study', () => {
  const study = hhDtStudy();
  it('spikes once the current is on, and the reference is stable across two tiny steps', () => {
    expect(study.reference).toBeGreaterThan(0.5);
    expect(Math.abs((hhRun('rk4', 0.002).spikes[0] ?? NaN) - study.reference)).toBeLessThan(1e-3);
  });
  it('Euler error shrinks with dt and RK4 is far more accurate at every dt', () => {
    const e = study.points.map((p) => p.euler);
    expect(e[4]!).toBeLessThan(e[0]! / 5);
    for (const p of study.points) expect(p.rk4).toBeLessThan(p.euler / 10);
  });
});

describe('miniature Brunel network', () => {
  it('is deterministic and keeps the rate in a physiological range', () => {
    const a = brunelRaster(BRUNEL_MINI);
    const b = brunelRaster(BRUNEL_MINI);
    expect(a.spikes.length).toBe(b.spikes.length);
    expect(a.rate).toBeGreaterThan(1);
    expect(a.rate).toBeLessThan(60);
    // The page says this miniature is more regular than Poisson; keep the claim true.
    expect(a.cv).toBeLessThan(0.9);
  });
});

describe('compute estimate', () => {
  it('follows the stated formula', () => {
    const e = estimateCompute({ ...COMPUTE_DEFAULTS, neurons: 1000, synapsesPerNeuron: 100, rateHz: 10, ranks: 4 });
    expect(e.synapses).toBe(100_000);
    expect(e.memoryBytes).toBe(100_000 * 8 + 1000 * 64);
    expect(e.eventsPerSecond).toBe(1_000_000);
    expect(e.flopPerSecond).toBe(1000 * 10_000 * 10 + 1_000_000 * 10);
    expect(e.commBytesPerSecond).toBe(1000 * 10 * 8 * 4);
  });
  it('orders the ladder by neurons and formats SI units', () => {
    const flops = RUNGS.map((r) => rungEstimate(r).flopPerSecond);
    expect(flops[0]!).toBeLessThan(flops[1]!);
    expect(rungEstimate(RUNGS[6]!).flopPerSecond).toBeGreaterThan(1e15);
    expect(formatSi(1.5e12, 'FLOP/s')).toBe('1.50 TFLOP/s');
  });
});

describe('allow-lists', () => {
  it('accept their ids and nothing else', () => {
    for (const id of MODEL_IDS) expect(isModelId(id)).toBe(true);
    for (const id of SIMULATION_IDS) expect(isSimulationId(id)).toBe(true);
    expect(isModelId('airway-dexamethasone')).toBe(false);
    expect(isSimulationId('lif')).toBe(false);
  });
  it('lists every param page in the sitemap', () => {
    expect(aiSitemapRoutes().map((r) => r.loc)).toHaveLength(MODEL_IDS.length + SIMULATION_IDS.length);
  });
});
