/**
 * The whole-brain leaky integrate-and-fire network (params.ts), stepped on the CSR graph (graph.ts).
 *
 * One step of dt follows Brian 2's schedule, which the published model runs on:
 *   1. state update  every non-refractory neuron integrates v and g exactly over dt
 *   2. threshold     a non-refractory neuron with v above threshold spikes
 *   3. synapses      spikes from `delay` ago add w to their targets' g (a ring of spike lists, one slot per step);
 *                    Poisson inputs add W_syn x 250 to v of the stimulated neurons
 *   4. reset         a neuron that spiked goes to V_reset with g = 0 and starts its refractory period
 *
 * Event-driven: only neurons that are not at rest are integrated. A neuron joins the active list when input reaches
 * it and leaves when |v - V_rest| and |g| have both decayed below `REST_EPS` (0.001 mV, set to exactly rest), which
 * is the one approximation over the published model; at 7 mV from threshold it changes no spike. The cost of a
 * step is then the active neurons plus the edges of the spikes delivered, not the 138,639 neurons.
 *
 * Deterministic: the only randomness (Poisson input, spontaneous spikes) comes from one `mulberry32` stream.
 */
import { mulberry32 } from '@/lib/core/rng';
import type { FlyGraph } from './graph';
import { SHIU_PARAMS } from './params';
import type { LifParams } from './params';

export const REST_EPS = 1e-3;

export interface Drive {
  /** neuron indices that receive this Poisson input */
  idx: Int32Array;
  /** rate per neuron, Hz */
  rate: number;
}

export class FlyBrain {
  readonly n: number;
  readonly graph: FlyGraph;
  readonly p: LifParams;
  /** v - V_rest, mV */
  readonly u: Float32Array;
  /** synaptic conductance term, mV */
  readonly g: Float32Array;
  /** steps of refractory period left */
  readonly refr: Uint8Array;
  /** signed weight per edge, mV */
  readonly w: Float32Array;
  /** neurons that spiked in the last step */
  spikes: Int32Array;
  spikeCount = 0;
  /** steps taken */
  step = 0;
  /** spontaneous spikes per neuron per second (0 in the published model) */
  noiseHz = 0;

  private readonly active: Int32Array;
  private activeCount = 0;
  private readonly inActive: Uint8Array;
  private readonly noRefractory: Uint8Array;
  private readonly ring: Int32Array[];
  private readonly ringCount: Int32Array;
  private readonly delaySteps: number;
  private readonly refrSteps: number;
  private readonly decayG: number;
  private readonly decayU: number;
  private readonly gToU: number;
  private readonly theta: number;
  private readonly kick: number;
  private readonly rand: () => number;
  private drives = new Map<string, Drive>();

  constructor(graph: FlyGraph, params: Partial<LifParams> = {}, seed = 1) {
    this.graph = graph;
    this.n = graph.n;
    this.p = { ...SHIU_PARAMS, ...params };
    const p = this.p;
    const n = this.n;
    this.u = new Float32Array(n);
    this.g = new Float32Array(n);
    this.refr = new Uint8Array(n);
    this.active = new Int32Array(n);
    this.inActive = new Uint8Array(n);
    this.noRefractory = new Uint8Array(n);
    this.spikes = new Int32Array(Math.min(n, 1 << 16));
    this.delaySteps = Math.max(1, Math.round(p.delay / p.dt));
    this.refrSteps = Math.round(p.refractory / p.dt);
    this.ring = Array.from({ length: this.delaySteps }, () => new Int32Array(256));
    this.ringCount = new Int32Array(this.delaySteps);
    // exact solution of du/dt = (g - u)/tauM, dg/dt = -g/tauSyn over one step
    this.decayG = Math.exp(-p.dt / p.tauSyn);
    this.decayU = Math.exp(-p.dt / p.tauM);
    this.gToU =
      p.tauSyn === p.tauM
        ? (p.dt / p.tauM) * this.decayU
        : (p.tauSyn / (p.tauSyn - p.tauM)) * (this.decayG - this.decayU);
    this.theta = p.vThreshold - p.vRest;
    this.kick = p.wSyn * p.poissonScale;
    this.rand = mulberry32(seed);
    const e = graph.targets.length;
    this.w = new Float32Array(e);
    for (let i = 0; i < n; i++) {
      const s = graph.inhibitory[i] ? -p.wSyn : p.wSyn;
      for (let k = graph.offsets[i]!; k < graph.offsets[i + 1]!; k++) this.w[k] = s * graph.counts[k]!;
    }
  }

  /** Set (or with rate 0, clear) a named Poisson input. Its neurons lose their refractory period, as in model.py. */
  setDrive(name: string, idx: ArrayLike<number>, rate: number): void {
    const prev = this.drives.get(name);
    if (prev) for (const i of prev.idx) this.noRefractory[i] = 0;
    if (rate <= 0 || idx.length === 0) this.drives.delete(name);
    else this.drives.set(name, { idx: Int32Array.from(idx), rate });
    for (const d of this.drives.values()) for (const i of d.idx) this.noRefractory[i] = 1;
  }

  drive(name: string): Drive | undefined {
    return this.drives.get(name);
  }

  /** Neurons currently integrated (not at rest). */
  get activeNeurons(): number {
    return this.activeCount;
  }

  /** Back to rest: no spikes in flight, every neuron at V_rest. Drives are kept. */
  reset(): void {
    this.u.fill(0);
    this.g.fill(0);
    this.refr.fill(0);
    this.inActive.fill(0);
    this.activeCount = 0;
    this.ringCount.fill(0);
    this.spikeCount = 0;
    this.step = 0;
  }

  private wake(i: number): void {
    if (!this.inActive[i]) {
      this.inActive[i] = 1;
      this.active[this.activeCount++] = i;
    }
  }

  /** Advance one dt. Afterwards `spikes[0 .. spikeCount)` are the neurons that spiked in this step. */
  advance(): void {
    const { u, g, refr, active, inActive } = this;
    const dG = this.decayG;
    const dU = this.decayU;
    const gU = this.gToU;
    const theta = this.theta;
    let ns = 0;
    let spikes = this.spikes;

    // 1 + 2: integrate and threshold the active neurons; drop the ones back at rest
    let a = 0;
    while (a < this.activeCount) {
      const i = active[a]!;
      let r = refr[i]!;
      if (r > 0) {
        r--;
        refr[i] = r;
        if (r > 0) {
          a++;
          continue;
        }
      }
      const gi = g[i]!;
      const ui = u[i]! * dU + gi * gU;
      const gn = gi * dG;
      if (ui > theta) {
        if (ns === spikes.length) {
          const grown = new Int32Array(spikes.length * 2);
          grown.set(spikes);
          spikes = this.spikes = grown;
        }
        spikes[ns++] = i;
        u[i] = ui;
        g[i] = gn;
        a++;
      } else if (ui < REST_EPS && ui > -REST_EPS && gn < REST_EPS && gn > -REST_EPS) {
        u[i] = 0;
        g[i] = 0;
        inActive[i] = 0;
        active[a] = active[--this.activeCount]!;
      } else {
        u[i] = ui;
        g[i] = gn;
        a++;
      }
    }

    // 3: deliver the spikes of `delay` ago, then this step's Poisson input
    const slot = this.step % this.delaySteps;
    const list = this.ring[slot]!;
    const count = this.ringCount[slot]!;
    const { offsets, targets } = this.graph;
    const w = this.w;
    for (let s = 0; s < count; s++) {
      const j = list[s]!;
      const end = offsets[j + 1]!;
      for (let k = offsets[j]!; k < end; k++) {
        const t = targets[k]!;
        g[t]! += w[k]!;
        if (!inActive[t]) {
          inActive[t] = 1;
          active[this.activeCount++] = t;
        }
      }
    }
    const dt = this.p.dt / 1000;
    for (const d of this.drives.values()) {
      const pr = d.rate * dt;
      for (let q = 0; q < d.idx.length; q++) {
        if (this.rand() < pr) {
          const i = d.idx[q]!;
          u[i]! += this.kick;
          this.wake(i);
        }
      }
    }
    if (this.noiseHz > 0) {
      // Poisson count over all neurons (Knuth for small means, normal above), each a spike-strength input
      const mean = this.n * this.noiseHz * dt;
      let k = 0;
      if (mean < 30) {
        const L = Math.exp(-mean);
        let prod = this.rand();
        while (prod > L) {
          k++;
          prod *= this.rand();
        }
      } else {
        const z = Math.sqrt(-2 * Math.log(this.rand() || 1e-12)) * Math.cos(2 * Math.PI * this.rand());
        k = Math.max(0, Math.round(mean + Math.sqrt(mean) * z));
      }
      for (let q = 0; q < k; q++) {
        const i = Math.floor(this.rand() * this.n);
        u[i]! += this.kick;
        this.wake(i);
      }
    }

    // 4: reset this step's spikes and queue them for delivery `delay` from now (the slot just emptied)
    let out = list;
    if (ns > out.length) {
      out = new Int32Array(Math.max(ns, out.length * 2));
      this.ring[slot] = out;
    }
    const noRef = this.noRefractory;
    const rs = this.refrSteps;
    for (let s = 0; s < ns; s++) {
      const i = spikes[s]!;
      u[i] = 0; // V_reset = V_rest in this model
      g[i] = 0;
      refr[i] = noRef[i] ? 0 : rs;
      out[s] = i;
    }
    this.ringCount[slot] = ns;
    this.spikeCount = ns;
    this.step++;
  }
}
