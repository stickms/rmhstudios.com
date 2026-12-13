/**
 * The brain lab's network kernel: spiking populations on a fixed 0.5 ms step, in typed arrays.
 *
 * - State is Float32Array per cell (v, and u for Izhikevich cells); cells of one population are contiguous, so the
 *   update loop runs population by population with that population's constants in registers.
 * - Connectivity is compressed sparse rows by source cell (`rowStart`, `tgt`, `w`, `synProj`), drawn per projection
 *   with geometric skipping, so building costs time in proportion to the synapses made, not to the pairs considered.
 * - Spikes are events. A spike walks its source's row once and adds the signed weight into a ring of future input,
 *   `R` steps deep, at the slot its delay (plus any jitter) lands on. A cell reads and clears its slot each step.
 * - Noise is first class: membrane noise (Gaussian current), background Poisson drive (Bernoulli below 0.25 events per
 *   step, a Gaussian with the same mean and variance above), synaptic failure and arrival jitter.
 * - Pair-based STDP with exponential traces (Song, Miller & Abbott 2000) on projections marked plastic.
 *
 * The three models share units: v in mV, every input a jump in mV.
 *   lif   tau 20 ms, rest -70, threshold -50, reset -60, 2 ms refractory (Brunel 2000's cell, shifted by -70 mV)
 *   izh   Izhikevich (2003), forward Euler at 0.5 ms with v clamped at -100 mV
 *   rate  an input potential that leaks to -70 mV with tau 10 ms; the cell fires as a Poisson process at
 *         200 Hz x sigmoid((v + 60) / 3)
 *
 * Seeded and deterministic: the same composition gives the same spikes on every run and every machine. Pure TS, no DOM.
 */
import { mulberry32 } from '@/lib/core/rng';
import { DT, IZH_TYPES, LIMITS, expectedSynapses, totalCells } from './types';
import type { Composition, NeuronModel } from './types';

/** Ring depth: the longest delay plus the longest jitter, in steps, plus the current slot. */
export const RING = Math.round((LIMITS.delay + LIMITS.jitter) / DT) + 1;
const GAUSS_N = 1 << 14;
const LIF = { rest: -70, th: -50, reset: -60, tau: 20, ref: 2 };
const RATE = { rest: -70, tau: 10, half: -60, slope: 3, max: 200 };
/** The sigmoid's value at rest, taken off so a unit at rest is silent; what is left is rescaled to reach `max`. */
const RATE_FLOOR = 1 / (1 + Math.exp(-(RATE.rest - RATE.half) / RATE.slope));
const RATE_GAIN = 1 / (1 - RATE_FLOOR);
/** Raster rows the recorder keeps, shared out among populations by size. */
export const RASTER_ROWS = 360;

export interface PopRuntime {
  id: string;
  start: number;
  end: number;
  model: NeuronModel;
  sign: number;
  a: number;
  b: number;
  c: number;
  d: number;
  noiseSd: number;
  drive: number;
  driveWeight: number;
  pulse: { rate: number; start: number; period: number; duration: number } | null;
  rowStart: number;
  rows: number;
}

export interface Network {
  n: number;
  synapses: number;
  pops: PopRuntime[];
  popOf: Uint16Array;
  v: Float32Array;
  u: Float32Array;
  ref: Uint8Array;
  rowStart: Uint32Array;
  tgt: Uint32Array;
  w: Float32Array;
  synProj: Uint16Array;
  projIds: string[];
  projDelay: Int32Array;
  projWeight: Float32Array;
  projWMax: Float32Array;
  projPlastic: Uint8Array;
  ring: Float32Array;
  failure: number;
  jitterSteps: number;
  plastic: boolean;
  aPlus: number;
  aMinus: number;
  decayPlus: number;
  decayMinus: number;
  xPre: Float32Array;
  yPost: Float32Array;
  inStart: Uint32Array;
  inSyn: Uint32Array;
  inSrc: Uint32Array;
  rasterRow: Int32Array;
  rows: number;
  rand: () => number;
  gauss: Float32Array;
  /** Per step: the ring offset of a spike arriving `d` steps from now, so delivery does no modulo per synapse. */
  slotOff: Int32Array;
  step: number;
  /** What a hot patch may change without a rebuild; anything else in the composition means a rebuild. */
  shape: string;
}

/** What the recorder holds between two reads. Arrays grow; `clear()` keeps them. */
export class Recorder {
  spikes = new Float32Array(8192);
  nSpikes = 0;
  /** Spike counts per population per bin of `binSteps` steps. */
  readonly binSteps: number;
  bins: Float32Array;
  nBins = 0;
  private acc: Float32Array;
  private accSteps = 0;
  trace = new Float32Array(4096);
  nTrace = 0;
  probe = 0;
  constructor(
    readonly pops: number,
    binMs = 5,
  ) {
    this.binSteps = Math.max(1, Math.round(binMs / DT));
    this.acc = new Float32Array(pops);
    this.bins = new Float32Array(pops * 64);
  }
  spike(t: number, row: number) {
    if (this.nSpikes * 2 + 2 > this.spikes.length) {
      const g = new Float32Array(this.spikes.length * 2);
      g.set(this.spikes);
      this.spikes = g;
    }
    this.spikes[this.nSpikes * 2] = t;
    this.spikes[this.nSpikes * 2 + 1] = row;
    this.nSpikes++;
  }
  count(pop: number) {
    this.acc[pop]!++;
  }
  endStep(v: number) {
    if (this.nTrace >= this.trace.length) {
      const g = new Float32Array(this.trace.length * 2);
      g.set(this.trace);
      this.trace = g;
    }
    this.trace[this.nTrace++] = v;
    if (++this.accSteps >= this.binSteps) {
      if ((this.nBins + 1) * this.pops > this.bins.length) {
        const g = new Float32Array(this.bins.length * 2);
        g.set(this.bins);
        this.bins = g;
      }
      this.bins.set(this.acc, this.nBins * this.pops);
      this.nBins++;
      this.acc.fill(0);
      this.accSteps = 0;
    }
  }
  clear() {
    this.nSpikes = 0;
    this.nBins = 0;
    this.nTrace = 0;
  }
}

export type BuildResult = { ok: true; net: Network } | { ok: false; reason: 'empty' | 'too-many-cells' | 'too-many-synapses' };

function shapeOf(c: Composition): string {
  return JSON.stringify([
    c.seed,
    c.populations.map((p) => [p.id, p.size]),
    c.projections.map((p) => [p.id, p.from, p.to, p.p, p.plastic]),
  ]);
}

function gaussTable(rand: () => number): Float32Array {
  const g = new Float32Array(GAUSS_N);
  for (let i = 0; i < GAUSS_N; i += 2) {
    const u1 = Math.max(rand(), 1e-12);
    const u2 = rand();
    const r = Math.sqrt(-2 * Math.log(u1));
    g[i] = r * Math.cos(2 * Math.PI * u2);
    g[i + 1] = r * Math.sin(2 * Math.PI * u2);
  }
  return g;
}

/** Builds a network from a composition: cells, synapses, the ring and the recorder's row map. */
export function buildNetwork(c: Composition): BuildResult {
  const n = totalCells(c);
  if (!n) return { ok: false, reason: 'empty' };
  if (n > LIMITS.cells) return { ok: false, reason: 'too-many-cells' };
  const expected = expectedSynapses(c);
  if (expected > LIMITS.synapses) return { ok: false, reason: 'too-many-synapses' };
  const rand = mulberry32(c.seed);
  const popIndex = new Map<string, number>();
  const pops: PopRuntime[] = [];
  const popOf = new Uint16Array(n);
  let at = 0;
  c.populations.forEach((p, k) => {
    popIndex.set(p.id, k);
    popOf.fill(k, at, at + p.size);
    pops.push({
      id: p.id,
      start: at,
      end: at + p.size,
      model: p.model,
      sign: 1,
      a: 0,
      b: 0,
      c: 0,
      d: 0,
      noiseSd: 0,
      drive: 0,
      driveWeight: 0,
      pulse: null,
      rowStart: 0,
      rows: 0,
    });
    at += p.size;
  });
  // Raster rows: every population gets at least min(size, 6) rows, the rest shared by size.
  let rowAt = 0;
  const rasterRow = new Int32Array(n).fill(-1);
  for (const pr of pops) {
    const size = pr.end - pr.start;
    const rows = Math.min(size, Math.max(Math.min(size, 6), Math.round((RASTER_ROWS * size) / n)));
    pr.rowStart = rowAt;
    pr.rows = rows;
    for (let r = 0; r < rows; r++) rasterRow[pr.start + r] = rowAt + r;
    rowAt += rows;
  }
  // Synapses, by source cell, projection after projection.
  const byFrom = new Map<number, number[]>();
  c.projections.forEach((pr, k) => {
    const f = popIndex.get(pr.from)!;
    (byFrom.get(f) ?? byFrom.set(f, []).get(f)!).push(k);
  });
  let cap = Math.ceil(expected * 1.08) + 1024;
  let tgt = new Uint32Array(cap);
  let synProj = new Uint16Array(cap);
  const rowStart = new Uint32Array(n + 1);
  let m = 0;
  const grow = () => {
    cap = Math.ceil(cap * 1.5);
    const t2 = new Uint32Array(cap);
    t2.set(tgt);
    tgt = t2;
    const p2 = new Uint16Array(cap);
    p2.set(synProj);
    synProj = p2;
  };
  for (let pi = 0; pi < pops.length; pi++) {
    const projs = byFrom.get(pi) ?? [];
    for (let i = pops[pi]!.start; i < pops[pi]!.end; i++) {
      rowStart[i] = m;
      for (const k of projs) {
        const pr = c.projections[k]!;
        const to = pops[popIndex.get(pr.to)!]!;
        if (pr.p <= 0) continue;
        const size = to.end - to.start;
        if (pr.p >= 1) {
          for (let j = to.start; j < to.end; j++) {
            if (j === i) continue;
            if (m >= cap) grow();
            tgt[m] = j;
            synProj[m++] = k;
          }
          continue;
        }
        const lq = Math.log(1 - pr.p);
        let j = -1;
        for (;;) {
          j += 1 + Math.floor(Math.log(1 - rand()) / lq);
          if (j >= size) break;
          const cell = to.start + j;
          if (cell === i) continue;
          if (m >= cap) grow();
          tgt[m] = cell;
          synProj[m++] = k;
        }
      }
    }
  }
  rowStart[n] = m;
  const nProj = c.projections.length;
  const net: Network = {
    n,
    synapses: m,
    pops,
    popOf,
    v: new Float32Array(n),
    u: new Float32Array(n),
    ref: new Uint8Array(n),
    rowStart,
    tgt: tgt.subarray(0, m),
    w: new Float32Array(m),
    synProj: synProj.subarray(0, m),
    projIds: c.projections.map((p) => p.id),
    projDelay: new Int32Array(nProj),
    projWeight: new Float32Array(nProj).fill(NaN),
    projWMax: new Float32Array(nProj),
    projPlastic: Uint8Array.from(c.projections, (p) => (p.plastic ? 1 : 0)),
    ring: new Float32Array(RING * n),
    failure: 0,
    jitterSteps: 0,
    plastic: c.projections.some((p) => p.plastic),
    aPlus: 0,
    aMinus: 0,
    decayPlus: 1,
    decayMinus: 1,
    xPre: new Float32Array(0),
    yPost: new Float32Array(0),
    inStart: new Uint32Array(0),
    inSyn: new Uint32Array(0),
    inSrc: new Uint32Array(0),
    rasterRow,
    rows: rowAt,
    rand: mulberry32((c.seed ^ 0x2545f491) >>> 0),
    gauss: gaussTable(rand),
    slotOff: new Int32Array(RING),
    step: 0,
    shape: shapeOf(c),
  };
  if (net.plastic) {
    // An index of the plastic synapses by target, for the potentiation a postsynaptic spike causes.
    const plasticProj = net.projPlastic;
    const count = new Uint32Array(n + 1);
    let total = 0;
    for (let s = 0; s < m; s++) {
      if (!plasticProj[net.synProj[s]!]) continue;
      count[net.tgt[s]! + 1]!++;
      total++;
    }
    for (let i = 0; i < n; i++) count[i + 1]! += count[i]!;
    const fill = count.slice(0, n);
    const inSyn = new Uint32Array(total);
    const inSrc = new Uint32Array(total);
    for (let i = 0; i < n; i++) {
      for (let s = rowStart[i]!; s < rowStart[i + 1]!; s++) {
        if (!plasticProj[net.synProj[s]!]) continue;
        const slot = fill[net.tgt[s]!]!++;
        inSyn[slot] = s;
        inSrc[slot] = i;
      }
    }
    net.inStart = count;
    net.inSyn = inSyn;
    net.inSrc = inSrc;
    net.xPre = new Float32Array(n);
    net.yPost = new Float32Array(n);
  }
  applyParams(net, c);
  // A spread of starting potentials, so the network does not begin in lockstep.
  for (const pr of pops) {
    for (let i = pr.start; i < pr.end; i++) {
      if (pr.model === 'izh') {
        net.v[i] = -70 + rand() * 10;
        net.u[i] = pr.b * net.v[i]!;
      } else if (pr.model === 'lif') net.v[i] = LIF.rest + rand() * (LIF.th - LIF.rest);
      else net.v[i] = RATE.rest;
    }
  }
  return { ok: true, net };
}

/** Writes the parameters a hot patch may change: models, noise, drive, signs, weights, delays, network noise, STDP. */
function applyParams(net: Network, c: Composition) {
  c.populations.forEach((p, k) => {
    const pr = net.pops[k]!;
    const changedModel = pr.model !== p.model;
    pr.model = p.model;
    pr.sign = p.kind === 'inh' ? -1 : 1;
    const iz = IZH_TYPES.find((t) => t.id === p.izh) ?? IZH_TYPES[0]!;
    pr.a = iz.a;
    pr.b = iz.b;
    pr.c = iz.c;
    pr.d = iz.d;
    pr.noiseSd = p.noise * Math.sqrt(DT);
    pr.drive = p.drive;
    pr.driveWeight = p.driveWeight;
    pr.pulse = p.pulse && p.pulse.rate > 0 ? { ...p.pulse } : null;
    if (changedModel) {
      for (let i = pr.start; i < pr.end; i++) {
        net.v[i] = p.model === 'lif' ? LIF.rest : p.model === 'rate' ? RATE.rest : -65;
        net.u[i] = pr.b * net.v[i]!;
        net.ref[i] = 0;
      }
    }
  });
  const changed: number[] = [];
  c.projections.forEach((p, k) => {
    net.projDelay[k] = Math.max(1, Math.round(p.delay / DT));
    net.projWMax[k] = p.weight * c.stdp.wMaxScale;
    if (net.projWeight[k] !== p.weight) {
      net.projWeight[k] = p.weight;
      changed.push(k);
    }
  });
  if (changed.length) {
    const set = new Uint8Array(c.projections.length);
    for (const k of changed) set[k] = 1;
    for (let s = 0; s < net.synapses; s++) {
      const k = net.synProj[s]!;
      if (set[k]) net.w[s] = net.projWeight[k]!;
    }
  }
  net.failure = c.noise.failure;
  net.jitterSteps = Math.round(c.noise.jitter / DT);
  net.aPlus = c.stdp.aPlus;
  net.aMinus = c.stdp.aMinus;
  net.decayPlus = Math.exp(-DT / c.stdp.tauPlus);
  net.decayMinus = Math.exp(-DT / c.stdp.tauMinus);
}

/**
 * Brings a running network up to date with an edited composition. Parameters change in place and the run goes on;
 * a change of shape (a size, a probability, a population or projection added or removed, plasticity switched, the
 * seed) needs a rebuild, and the result says so.
 */
export function patchNetwork(net: Network, c: Composition): 'patched' | 'rebuild' {
  if (shapeOf(c) !== net.shape) return 'rebuild';
  applyParams(net, c);
  return 'patched';
}

function pulseRate(pr: PopRuntime, t: number): number {
  const p = pr.pulse;
  if (!p || t < p.start) return 0;
  return (t - p.start) % p.period < p.duration ? p.rate : 0;
}

function deliver(net: Network, i: number, rec: Recorder | null, pop: number, t: number) {
  if (rec) {
    rec.count(pop);
    const row = net.rasterRow[i]!;
    if (row >= 0) rec.spike(t, row);
  }
  const { ring, tgt, w, synProj, projDelay, rand, failure, jitterSteps, slotOff } = net;
  const sign = net.pops[pop]!.sign;
  const end = net.rowStart[i + 1]!;
  if (failure > 0 || jitterSteps > 0) {
    for (let s = net.rowStart[i]!; s < end; s++) {
      if (failure > 0 && rand() < failure) continue;
      let d = projDelay[synProj[s]!]!;
      if (jitterSteps > 0) d += (rand() * (jitterSteps + 1)) | 0;
      ring[slotOff[d]! + tgt[s]!]! += sign * w[s]!;
    }
  } else {
    for (let s = net.rowStart[i]!; s < end; s++) ring[slotOff[projDelay[synProj[s]!]!]! + tgt[s]!]! += sign * w[s]!;
  }
  if (net.plastic) {
    // Depression: this presynaptic spike after the targets' recent spikes. Then the presynaptic trace.
    const y = net.yPost;
    for (let s = net.rowStart[i]!; s < end; s++) {
      const k = synProj[s]!;
      if (!net.projPlastic[k]) continue;
      const wm = net.projWMax[k]!;
      const nw = w[s]! - net.aMinus * wm * y[tgt[s]!]!;
      w[s] = nw < 0 ? 0 : nw;
    }
    net.xPre[i]! += 1;
    // Potentiation: this postsynaptic spike after its plastic inputs' recent spikes.
    const x = net.xPre;
    for (let q = net.inStart[i]!; q < net.inStart[i + 1]!; q++) {
      const s = net.inSyn[q]!;
      const wm = net.projWMax[synProj[s]!]!;
      const nw = w[s]! + net.aPlus * wm * x[net.inSrc[q]!]!;
      w[s] = nw > wm ? wm : nw;
    }
    y[i]! += 1;
  }
}

/** Advances the network by `steps` steps of 0.5 ms, recording into `rec` when given. */
export function stepNetwork(net: Network, steps: number, rec: Recorder | null = null) {
  const { n, ring, v, u, ref, gauss, rand } = net;
  const lifDecay = Math.exp(-DT / LIF.tau);
  const rateDecay = Math.exp(-DT / RATE.tau);
  const refSteps = Math.round(LIF.ref / DT);
  const gMask = GAUSS_N - 1;
  for (let s = 0; s < steps; s++) {
    const t = net.step * DT;
    const slot = (net.step % RING) * n;
    for (let d = 0; d < RING; d++) net.slotOff[d] = ((net.step + d) % RING) * n;
    if (net.plastic) {
      const dp = net.decayPlus;
      const dm = net.decayMinus;
      for (let i = 0; i < n; i++) {
        net.xPre[i]! *= dp;
        net.yPost[i]! *= dm;
      }
    }
    for (let k = 0; k < net.pops.length; k++) {
      const pr = net.pops[k]!;
      const rate = pr.drive + pulseRate(pr, t);
      const lam = (rate * DT) / 1000;
      const wDrive = pr.driveWeight;
      // Below 0.25 events per step the drive is Bernoulli; above it, a Gaussian folded in with the membrane noise.
      const bern = lam > 0 && lam < 0.25 && wDrive > 0;
      const mean = bern ? 0 : lam * wDrive;
      const sd = Math.sqrt(pr.noiseSd * pr.noiseSd + (bern ? 0 : lam * wDrive * wDrive));
      const noisy = sd > 0;
      const end = pr.end;
      if (pr.model === 'lif') {
        for (let i = pr.start; i < end; i++) {
          let x = ring[slot + i]!;
          ring[slot + i] = 0;
          if (ref[i]! > 0) {
            ref[i]!--;
            continue;
          }
          if (bern && rand() < lam) x += wDrive;
          if (noisy) x += mean + sd * gauss[(rand() * GAUSS_N) & gMask]!;
          else x += mean;
          const nv = LIF.rest + (v[i]! - LIF.rest) * lifDecay + x;
          if (nv >= LIF.th) {
            v[i] = LIF.reset;
            ref[i] = refSteps;
            deliver(net, i, rec, k, t);
          } else v[i] = nv < -100 ? -100 : nv;
        }
      } else if (pr.model === 'izh') {
        const { a, b, c, d } = pr;
        for (let i = pr.start; i < end; i++) {
          let x = ring[slot + i]!;
          ring[slot + i] = 0;
          if (bern && rand() < lam) x += wDrive;
          if (noisy) x += mean + sd * gauss[(rand() * GAUSS_N) & gMask]!;
          else x += mean;
          const vi = v[i]!;
          const ui = u[i]!;
          let nv = vi + DT * (0.04 * vi * vi + 5 * vi + 140 - ui) + x;
          const nu = ui + DT * a * (b * vi - ui);
          if (nv >= 30) {
            v[i] = c;
            u[i] = nu + d;
            deliver(net, i, rec, k, t);
          } else {
            if (nv < -100) nv = -100;
            v[i] = nv;
            u[i] = nu;
          }
        }
      } else {
        const pmax = (RATE.max * DT) / 1000;
        for (let i = pr.start; i < end; i++) {
          let x = ring[slot + i]!;
          ring[slot + i] = 0;
          if (bern && rand() < lam) x += wDrive;
          if (noisy) x += mean + sd * gauss[(rand() * GAUSS_N) & gMask]!;
          else x += mean;
          let nv = RATE.rest + (v[i]! - RATE.rest) * rateDecay + x;
          if (nv < -100) nv = -100;
          else if (nv > 0) nv = 0;
          v[i] = nv;
          const sig = 1 / (1 + Math.exp(-(nv - RATE.half) / RATE.slope));
          const act = sig > RATE_FLOOR ? (sig - RATE_FLOOR) * RATE_GAIN : 0;
          u[i] = act;
          if (rand() < act * pmax) deliver(net, i, rec, k, t);
        }
      }
    }
    net.step++;
    if (rec) rec.endStep(v[rec.probe] ?? 0);
  }
}

/** Mean rate (Hz) of each population over `ms` of simulated time; a convenience for tests and summaries. */
export function measureRates(net: Network, ms: number): number[] {
  const P = net.pops.length;
  const rec = new Recorder(P, DT);
  const steps = Math.round(ms / DT);
  const counts = new Float64Array(P);
  for (let done = 0; done < steps; ) {
    const chunk = Math.min(2000, steps - done);
    rec.clear();
    stepNetwork(net, chunk, rec);
    done += chunk;
    for (let b = 0; b < rec.nBins; b++) for (let k = 0; k < P; k++) counts[k]! += rec.bins[b * P + k]!;
  }
  return net.pops.map((p, k) => counts[k]! / (p.end - p.start) / (ms / 1000));
}

/** The weights of one projection, for the inspector's distribution after plasticity. */
export function projectionWeights(net: Network, projId: string): Float32Array {
  const k = net.projIds.indexOf(projId);
  if (k < 0) return new Float32Array(0);
  let count = 0;
  for (let s = 0; s < net.synapses; s++) if (net.synProj[s] === k) count++;
  const out = new Float32Array(count);
  let j = 0;
  for (let s = 0; s < net.synapses; s++) if (net.synProj[s] === k) out[j++] = net.w[s]!;
  return out;
}
