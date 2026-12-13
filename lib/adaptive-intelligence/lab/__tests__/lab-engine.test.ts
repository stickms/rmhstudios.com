/**
 * The brain lab's engines (lib/adaptive-intelligence/lab): the spiking kernel behind Compose, the genome and the world
 * behind Evolve, the presets and the share-link codec. The codec reads untrusted input from a URL or a file, so its
 * clamping is tested; the kernel and the world are tested on the behaviour the page states about them.
 */
import { describe, expect, it } from 'vitest';
import { mulberry32 } from '@/lib/core/rng';
import { lifRate } from '@/lib/adaptive-intelligence/neuro';
import { genomeToComposition } from '../bridge';
import type { BrainNames } from '../bridge';
import { duplicateModule, isValidGenome, mutate, randomGenome } from '../genome';
import type { Genome } from '../genome';
import { buildNetwork, measureRates } from '../kernel';
import { PRESETS, starterComposition } from '../presets';
import { SOURCES } from '../sources';
import { DEFAULT_NOISE, DEFAULT_STDP, LIMITS, decodeComposition, encodeComposition, parseComposition } from '../types';
import type { Composition, Population } from '../types';
import { DEFAULT_WORLD, World } from '../world';

const cell = (id: string, patch: Partial<Population> = {}): Population => ({
  id,
  name: id,
  kind: 'exc',
  model: 'lif',
  izh: 'rs',
  size: 200,
  noise: 0,
  drive: 0,
  driveWeight: 0.5,
  pulse: null,
  x: 0.5,
  y: 0.5,
  ...patch,
});

const comp = (populations: Population[], projections: Composition['projections'] = []): Composition => ({
  version: 1,
  name: 'test',
  seed: 7,
  populations,
  projections,
  noise: { ...DEFAULT_NOISE },
  stdp: { ...DEFAULT_STDP },
});

function rates(c: Composition, ms = 2000): number[] {
  const r = buildNetwork(c);
  if (!r.ok) throw new Error(r.reason);
  measureRates(r.net, 200); // settle
  return measureRates(r.net, ms);
}

describe('kernel', () => {
  it('keeps a cell at rest silent', () => {
    for (const model of ['lif', 'izh', 'rate'] as const) {
      const [hz] = rates(comp([cell('a', { model })]), 1000);
      expect(hz).toBe(0);
    }
  });

  it('fires a driven leaky cell near the analytic rate', () => {
    // 10 kHz of 0.15 mV events on a 20 ms membrane: a mean depolarisation of 30 mV with little spread, so the rate is
    // close to the noiseless leaky cell's under that drive (rest -70, threshold -50, reset -60, 2 ms refractory).
    const [hz] = rates(comp([cell('a', { drive: 10_000, driveWeight: 0.15 })]));
    const expected = lifRate(30 / 40, { tauM: 20, vRest: -70, vReset: -60, vTh: -50, R: 40, tRef: 2 });
    expect(expected).toBeGreaterThan(55);
    expect(hz!).toBeGreaterThan(expected * 0.8);
    expect(hz!).toBeLessThan(expected * 1.2);
  });

  it('lets inhibition suppress a driven population', () => {
    const driven = cell('e', { drive: 10_000, driveWeight: 0.15 });
    const free = rates(comp([driven]))[0]!;
    const inh = cell('i', { kind: 'inh', size: 100, drive: 10_000, driveWeight: 0.15 });
    const held = rates(comp([driven, inh], [{ id: 'ie', from: 'i', to: 'e', p: 0.2, weight: 3, delay: 1, plastic: false }]))[0]!;
    expect(free).toBeGreaterThan(30);
    expect(held).toBeLessThan(free * 0.5);
  });

  it('is deterministic for a seed', () => {
    const c = starterComposition();
    expect(rates(c, 500)).toEqual(rates(c, 500));
  });

  it('refuses networks past the limits', () => {
    const big = comp([cell('a', { size: LIMITS.cellsPerPopulation }), cell('b', { size: LIMITS.cellsPerPopulation }), cell('c', { size: LIMITS.cellsPerPopulation })]);
    const r = buildNetwork(big);
    expect(r.ok).toBe(false);
  });
});

describe('presets', () => {
  it('build within the limits and cite real sources', () => {
    for (const p of PRESETS) {
      const c = p.build();
      expect(parseComposition(c)).not.toBeNull();
      const r = buildNetwork(c);
      expect(r.ok, p.id).toBe(true);
      expect(p.sources.length).toBeGreaterThan(0);
      for (const s of p.sources) expect(SOURCES[s].url).toMatch(/^https:\/\/doi\.org\/10\./);
    }
  });
});

describe('share links and files', () => {
  it('round-trips a composition through the link', () => {
    const c = starterComposition();
    expect(decodeComposition(encodeComposition(c))).toEqual(parseComposition(c));
  });

  it('clamps and drops what a hostile file holds', () => {
    const c = parseComposition({
      version: 1,
      name: 'x\u0007y'.repeat(30),
      seed: 1,
      populations: [
        { ...cell('a'), size: 1e9, drive: -5, noise: Infinity },
        { ...cell('bad id!') },
      ],
      projections: [{ id: 'p', from: 'a', to: 'nowhere', p: 3, weight: 1e6, delay: -1, plastic: true }],
      noise: { failure: 2, jitter: 1e9 },
    });
    expect(c).not.toBeNull();
    expect([...c!.name].every((ch) => ch.charCodeAt(0) >= 0x20)).toBe(true);
    expect(c!.name.length).toBeLessThanOrEqual(60);
    expect(c!.populations.every((p) => p.name.length <= LIMITS.nameLength)).toBe(true);
    expect(c!.populations.every((p) => p.size <= LIMITS.cellsPerPopulation && p.drive >= 0)).toBe(true);
    expect(c!.projections.every((p) => c!.populations.some((q) => q.id === p.to))).toBe(true);
    expect(c!.noise.failure).toBeLessThanOrEqual(1);
    expect(decodeComposition('not base64 at all')).toBeNull();
  });
});

describe('genome', () => {
  it('stays valid through long runs of mutation', () => {
    const rand = mulberry32(3);
    for (let line = 0; line < 20; line++) {
      let g = randomGenome(rand);
      for (let k = 0; k < 400; k++) {
        g = mutate(g, rand, { rate: 3 });
        expect(isValidGenome(g)).toBe(true);
      }
    }
  });

  it('copies a module with its wiring', () => {
    const rand = mulberry32(5);
    let g = randomGenome(rand);
    for (let k = 0; k < 200 && g.hidden.length < 3; k++) g = mutate(g, rand, { rate: 3 });
    expect(g.hidden.length).toBeGreaterThan(0);
    const before = g.hidden.length;
    expect(duplicateModule(g, rand)).toBe(true);
    expect(g.hidden.length).toBeGreaterThan(before);
    expect(g.duplications).toBeGreaterThan(0);
    expect(isValidGenome(g)).toBe(true);
  });

  it('opens in Compose as a valid composition', () => {
    const rand = mulberry32(9);
    let g = randomGenome(rand);
    for (let k = 0; k < 300; k++) g = mutate(g, rand, { rate: 2 });
    const names = { hidden: (n: number) => `n${n}`, title: 'brain' } as unknown as BrainNames;
    for (const k of ['food-l', 'food-r', 'pred-l', 'pred-r', 'light-l', 'light-r', 'motor-l', 'motor-r'] as const) (names as Record<string, unknown>)[k] = k;
    const c = genomeToComposition(g, names);
    expect(parseComposition(c)).not.toBeNull();
    expect(buildNetwork(c).ok).toBe(true);
  });
});

describe('world', () => {
  // Crossed wiring (left eye to right motor) turns an agent toward what it sees: Braitenberg's vehicle 2b.
  const seeker: Genome = {
    hidden: [],
    motorBias: [1.1, 1.1],
    conns: [
      { from: 0, to: 7, w: 1 },
      { from: 1, to: 6, w: 1 },
    ],
    nextId: 8,
    nextModule: 1,
    duplications: 0,
  };
  const blind: Genome = { ...seeker, conns: [] };

  function eaten(g: Genome, seed: number): number {
    const w = new World({ ...DEFAULT_WORLD, population: 1, predators: 0, food: 30, seed }, [g]);
    for (let t = 0; t < DEFAULT_WORLD.lifetime; t++) if (w.step()) break;
    return w.agents[0]!.eaten;
  }

  it('lets a hand-wired food seeker eat more than the same body unwired', () => {
    let a = 0;
    let b = 0;
    for (let s = 1; s <= 6; s++) {
      a += eaten(seeker, s);
      b += eaten(blind, s);
    }
    expect(a).toBeGreaterThan(b * 1.5);
    expect(a).toBeGreaterThan(6);
  });

  it('runs generations and keeps the population size', () => {
    const w = new World({ ...DEFAULT_WORLD, population: 40, lifetime: 200, seed: 2 });
    const s1 = w.runGeneration();
    const s2 = w.runGeneration();
    expect(s2.generation).toBe(s1.generation + 1);
    expect(w.agents).toHaveLength(40);
    expect(w.agents.every((a) => isValidGenome(a.genome))).toBe(true);
  });
});
