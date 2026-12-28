// @vitest-environment node
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import { CORES } from '@/scripts/wasm/cores.mjs';
import { decodeGraph, graphFromEdges } from '../graph';
import { FlyBrain } from '../lif';
import { SHIU_PARAMS } from '../params';
import type { FlyMeta } from '../protocol';
import { BrainRunner } from '../runner';
import { FLY_DATASET } from '../dataset';

const core = new WebAssembly.Module(readFileSync(CORES.fly.wasmPath));

const steps = (ms: number) => Math.round(ms / SHIU_PARAMS.dt);

function spikesOf(brain: FlyBrain, neuron: number, ms: number): number {
  let n = 0;
  for (let s = 0; s < steps(ms); s++) {
    brain.advance();
    for (let q = 0; q < brain.spikeCount; q++) if (brain.spikes[q] === neuron) n++;
  }
  return n;
}

describe('the leaky integrate-and-fire network', () => {
  it('leaves an undriven network silent and at rest', () => {
    const brain = new FlyBrain(core, graphFromEdges(3, [{ pre: 0, post: 1, synapses: 50 }]));
    let total = 0;
    for (let s = 0; s < steps(500); s++) {
      brain.advance();
      total += brain.spikeCount;
    }
    expect(total).toBe(0);
    expect(brain.activeNeurons).toBe(0);
    expect(Array.from(brain.u)).toEqual([0, 0, 0]);
  });

  it('fires a Poisson-driven neuron at the drive rate', () => {
    const brain = new FlyBrain(core, graphFromEdges(1, []), {}, 42);
    brain.setDrive('d', [0], 100);
    const n = spikesOf(brain, 0, 10_000);
    // one input is enough for a spike (W_syn x 250 is far over the 7 mV gap); about 1000 expected in 10 s
    expect(n).toBeGreaterThan(900);
    expect(n).toBeLessThan(1100);
  });

  it('integrates one input exactly: the alpha-shaped response of the paper', () => {
    const brain = new FlyBrain(core, graphFromEdges(2, [{ pre: 0, post: 1, synapses: 10 }]));
    brain.g[1] = 10 * SHIU_PARAMS.wSyn;
    // wake neuron 1 through a zero-weight path: drive it at rate 0 is a no-op, so poke the state directly
    brain.wake(1);
    const t = 3; // ms
    for (let s = 0; s < steps(t); s++) brain.advance();
    const { tauM, tauSyn, wSyn } = SHIU_PARAMS;
    const g0 = 10 * wSyn;
    const exact = ((g0 * tauSyn) / (tauSyn - tauM)) * (Math.exp(-t / tauSyn) - Math.exp(-t / tauM));
    expect(brain.u[1]).toBeCloseTo(exact, 4);
    expect(brain.g[1]).toBeCloseTo(g0 * Math.exp(-t / tauSyn), 4);
  });

  it('delivers a spike after the synaptic delay', () => {
    const brain = new FlyBrain(core, graphFromEdges(2, [{ pre: 0, post: 1, synapses: 5 }]));
    brain.u[0] = 100;
    brain.wake(0);
    brain.advance(); // neuron 0 spikes in step 0
    expect(Array.from(brain.spikes.subarray(0, brain.spikeCount))).toEqual([0]);
    const delay = steps(SHIU_PARAMS.delay);
    for (let s = 1; s < delay; s++) {
      brain.advance();
      expect(brain.g[1]).toBe(0);
    }
    brain.advance();
    expect(brain.g[1]).toBeCloseTo(5 * SHIU_PARAMS.wSyn, 5);
  });

  it('holds a neuron refractory for 2.2 ms after a spike', () => {
    const brain = new FlyBrain(core, graphFromEdges(1, []));
    brain.u[0] = 100;
    brain.wake(0);
    brain.advance();
    expect(brain.spikeCount).toBe(1);
    brain.u[0] = 100; // input during the refractory period cannot make it fire
    for (let s = 1; s < steps(SHIU_PARAMS.refractory); s++) {
      brain.advance();
      expect(brain.spikeCount).toBe(0);
    }
    brain.advance();
    expect(brain.spikeCount).toBe(1);
  });

  it('suppresses a driven target through an inhibitory edge', () => {
    // 0 drives 2 hard; 1 (inhibitory) drives 2 harder with the opposite sign
    const edges = [
      { pre: 0, post: 2, synapses: 40 },
      { pre: 1, post: 2, synapses: 80 },
    ];
    const excited = new FlyBrain(core, graphFromEdges(3, edges, [1]), {}, 7);
    excited.setDrive('a', [0], 200);
    const alone = spikesOf(excited, 2, 2000);

    const both = new FlyBrain(core, graphFromEdges(3, edges, [1]), {}, 7);
    both.setDrive('a', [0], 200);
    both.setDrive('b', [1], 200);
    const inhibited = spikesOf(both, 2, 2000);

    expect(alone).toBeGreaterThan(50);
    expect(inhibited).toBeLessThan(alone / 10);
  });

  it('is deterministic for a seed', () => {
    const run = (seed: number) => {
      const b = new FlyBrain(core, graphFromEdges(4, [{ pre: 0, post: 1, synapses: 30 }]), {}, seed);
      b.setDrive('d', [0, 2], 80);
      const out: number[] = [];
      for (let s = 0; s < steps(300); s++) {
        b.advance();
        for (let q = 0; q < b.spikeCount; q++) out.push(s * 10 + b.spikes[q]!);
      }
      return out;
    };
    expect(run(3)).toEqual(run(3));
    expect(run(3)).not.toEqual(run(4));
  });
});

describe('the shipped connectome', () => {
  const dir = new URL('../../../../public/adaptive-intelligence/fly/', import.meta.url);
  const raw = gunzipSync(readFileSync(new URL('fly-brain-783.bin.gz', dir)));
  const graph = decodeGraph(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength));
  const meta = JSON.parse(readFileSync(new URL('fly-brain-783.json', dir), 'utf8')) as FlyMeta;

  it('decodes to the counts the page announces', () => {
    expect(graph.n).toBe(FLY_DATASET.neurons);
    expect(graph.targets.length).toBe(FLY_DATASET.edges);
    expect(meta.edges).toBe(FLY_DATASET.edges);
    let syn = 0;
    for (const c of graph.counts) syn += c;
    expect(syn).toBe(FLY_DATASET.synapses);
    expect(Math.min(...graph.counts.subarray(0, 10000))).toBeGreaterThanOrEqual(FLY_DATASET.minSyn);
    expect(readFileSync(new URL('fly-brain-783.bin.gz', dir)).byteLength).toBe(FLY_DATASET.bytes);
  });

  it('names every neuron the page drives and reads', () => {
    expect(meta.named.sugar.idx.length).toBeGreaterThan(15);
    expect(meta.named.jon.idx.length).toBeGreaterThan(100);
    for (const k of ['mn9', 'adn1', 'abn1', 'p9', 'dna01', 'dna02', 'gf'] as const) {
      expect(meta.named[k].left.length).toBeGreaterThan(0);
      expect(meta.named[k].right.length).toBeGreaterThan(0);
    }
  });

  it('extends the proboscis motor neuron at sugar: 100 Hz sugar GRN input drives MN9', () => {
    const runner = new BrainRunner(core, graph, meta, 1);
    runner.setDrive('sugar', 100);
    runner.run(steps(600));
    const frame = runner.endFrame({ rtf: 0, capacity: 0, running: true });
    const mn9 = Math.max(frame.rates[0]!, frame.rates[1]!);
    expect(mn9).toBeGreaterThan(20);
  });
});
