/**
 * The numerics behind the figures on the Adaptive Intelligence microsite. Every
 * curve and raster the site draws is computed here from the published equations,
 * not drawn by hand: the leaky integrate-and-fire neuron (exact exponential
 * integration between spikes), its analytic f-I curve, the Hodgkin-Huxley
 * squid-axon model stepped with forward Euler and with RK4 (for the dt study),
 * and a miniature current-based Brunel-style network.
 *
 * Pure and deterministic (seeded RNG), so server and client render identical SVG.
 */
import { mulberry32 } from '@/lib/core/rng';

/* ── leaky integrate-and-fire ─────────────────────────────────────────────── */

export interface LifParams {
  /** Membrane time constant, ms. */
  tauM: number;
  /** Resting and reset potential, mV. */
  vRest: number;
  vReset: number;
  /** Threshold, mV. */
  vTh: number;
  /** Membrane resistance, MOhm (so R * I is in mV when I is in nA). */
  R: number;
  /** Absolute refractory period, ms. */
  tRef: number;
}

export const LIF_DEFAULTS: LifParams = { tauM: 20, vRest: -70, vReset: -70, vTh: -50, R: 40, tRef: 2 };

/** The analytic firing rate (Hz) of a LIF neuron under constant current `I` (nA). 0 below rheobase. */
export function lifRate(I: number, p: LifParams = LIF_DEFAULTS): number {
  const drive = p.R * I; // steady-state depolarisation, mV
  const a = drive - (p.vReset - p.vRest);
  const b = drive - (p.vTh - p.vRest);
  if (b <= 0) return 0;
  const t = p.tauM * Math.log(a / b); // ms from reset to threshold
  return 1000 / (p.tRef + t);
}

export interface LifTrace {
  t: number[];
  v: number[];
  /** Spike times, ms. */
  spikes: number[];
}

/**
 * Integrates dV/dt = (-(V - Vrest) + R I) / tauM with the exponential Euler update,
 * which is exact for constant input, so the trace matches the closed form at any dt.
 */
export function lifTrace(I: number, T = 200, dt = 0.1, p: LifParams = LIF_DEFAULTS): LifTrace {
  const decay = Math.exp(-dt / p.tauM);
  const vInf = p.vRest + p.R * I;
  const t: number[] = [];
  const v: number[] = [];
  const spikes: number[] = [];
  let V = p.vReset;
  let refractory = 0;
  const steps = Math.round(T / dt);
  for (let i = 0; i <= steps; i++) {
    const now = i * dt;
    if (i % 5 === 0) {
      t.push(now);
      v.push(V);
    }
    if (refractory > 0) {
      refractory -= dt;
      V = p.vReset;
      continue;
    }
    V = vInf + (V - vInf) * decay;
    if (V >= p.vTh) {
      spikes.push(now);
      V = p.vReset;
      refractory = p.tRef;
    }
  }
  return { t, v, spikes };
}

/* ── Hodgkin-Huxley ───────────────────────────────────────────────────────── */

/** State: membrane potential (mV) and the gating variables m, h, n. */
export type Hh = readonly [number, number, number, number];

const HH = { cm: 1, gNa: 120, gK: 36, gL: 0.3, eNa: 50, eK: -77, eL: -54.387 };

export function alphaBeta(v: number) {
  const am = Math.abs(v + 40) < 1e-7 ? 1 : (0.1 * (v + 40)) / (1 - Math.exp(-(v + 40) / 10));
  const bm = 4 * Math.exp(-(v + 65) / 18);
  const ah = 0.07 * Math.exp(-(v + 65) / 20);
  const bh = 1 / (1 + Math.exp(-(v + 35) / 10));
  const an = Math.abs(v + 55) < 1e-7 ? 0.1 : (0.01 * (v + 55)) / (1 - Math.exp(-(v + 55) / 10));
  const bn = 0.125 * Math.exp(-(v + 65) / 80);
  return { am, bm, ah, bh, an, bn };
}

/** The right-hand side of the HH equations (ms time base, uA/cm^2 current) for injected current `I`. */
export function hhDeriv(s: Hh, I: number): Hh {
  const [v, m, h, n] = s;
  const { am, bm, ah, bh, an, bn } = alphaBeta(v);
  const iNa = HH.gNa * m ** 3 * h * (v - HH.eNa);
  const iK = HH.gK * n ** 4 * (v - HH.eK);
  const iL = HH.gL * (v - HH.eL);
  return [(I - iNa - iK - iL) / HH.cm, am * (1 - m) - bm * m, ah * (1 - h) - bh * h, an * (1 - n) - bn * n];
}

export const add = (a: Hh, b: Hh, k: number): Hh => [
  a[0] + k * b[0],
  a[1] + k * b[1],
  a[2] + k * b[2],
  a[3] + k * b[3],
];

/** The resting state: V = -65 mV with the gates at their steady values. */
export function hhRest(): Hh {
  const v = -65;
  const { am, bm, ah, bh, an, bn } = alphaBeta(v);
  return [v, am / (am + bm), ah / (ah + bh), an / (an + bn)];
}

export type HhMethod = 'euler' | 'rk4';

export interface HhRun {
  t: number[];
  v: number[];
  /** Upward crossings of 0 mV, linearly interpolated, ms. */
  spikes: number[];
}

/** Steps the HH neuron for `T` ms under a constant current `I` (uA/cm^2) and returns the trace (thinned to ~0.1 ms) and spike times. */
export function hhRun(method: HhMethod, dt: number, I = 10, T = 40): HhRun {
  let s = hhRest();
  const steps = Math.round(T / dt);
  const every = Math.max(1, Math.round(0.1 / dt));
  const t: number[] = [];
  const v: number[] = [];
  const spikes: number[] = [];
  for (let i = 0; i <= steps; i++) {
    if (i % every === 0) {
      t.push(i * dt);
      v.push(s[0]);
    }
    let next: Hh;
    if (method === 'euler') {
      next = add(s, hhDeriv(s, I), dt);
    } else {
      const k1 = hhDeriv(s, I);
      const k2 = hhDeriv(add(s, k1, dt / 2), I);
      const k3 = hhDeriv(add(s, k2, dt / 2), I);
      const k4 = hhDeriv(add(s, k3, dt), I);
      next = [
        s[0] + (dt / 6) * (k1[0] + 2 * k2[0] + 2 * k3[0] + k4[0]),
        s[1] + (dt / 6) * (k1[1] + 2 * k2[1] + 2 * k3[1] + k4[1]),
        s[2] + (dt / 6) * (k1[2] + 2 * k2[2] + 2 * k3[2] + k4[2]),
        s[3] + (dt / 6) * (k1[3] + 2 * k2[3] + 2 * k3[3] + k4[3]),
      ];
    }
    if (s[0] < 0 && next[0] >= 0) spikes.push((i + (0 - s[0]) / (next[0] - s[0])) * dt);
    s = next;
  }
  return { t, v, spikes };
}

export interface DtPoint {
  dt: number;
  euler: number;
  rk4: number;
}

/** The first-spike-time error (ms) of each method at each dt, against RK4 at dt = 0.001 ms. */
export function hhDtStudy(dts: readonly number[] = [0.2, 0.1, 0.05, 0.025, 0.01]): {
  reference: number;
  points: DtPoint[];
} {
  const reference = hhRun('rk4', 0.001).spikes[0] ?? NaN;
  const points = dts.map((dt) => ({
    dt,
    euler: Math.abs((hhRun('euler', dt).spikes[0] ?? NaN) - reference),
    rk4: Math.abs((hhRun('rk4', dt).spikes[0] ?? NaN) - reference),
  }));
  return { reference, points };
}

/* ── a miniature Brunel-style network ─────────────────────────────────────── */

export interface BrunelParams {
  nE: number;
  nI: number;
  /** Excitatory in-degree; inhibitory in-degree is a quarter of it, as in Brunel's 1000 / 250. */
  cE: number;
  /** Excitatory PSP amplitude, mV. */
  J: number;
  /** Relative inhibitory strength. */
  g: number;
  /** External rate relative to the threshold rate (Brunel's nu_ext / nu_thr). */
  eta: number;
  /** Synaptic delay, ms. */
  delay: number;
  dt: number;
  T: number;
  seed: number;
}

/**
 * Brunel (2000) uses 10,000 + 2,500 neurons and C_E = 1000; this is the same model at a twelfth of the size
 * (1,000 + 200 neurons, C_E = 100) with the coupling rescaled. It is a miniature: its regime is read off the
 * measured rate and CV, not assumed to match the full network.
 */
export const BRUNEL_MINI: BrunelParams = {
  nE: 800,
  nI: 200,
  cE: 100,
  J: 0.5,
  g: 7,
  eta: 1,
  delay: 1.5,
  dt: 0.1,
  T: 300,
  seed: 2000,
};

export interface Raster {
  /** [time ms, neuron index] for every spike; indices below `nE` are excitatory. */
  spikes: [number, number][];
  nE: number;
  n: number;
  T: number;
  /** Mean rate, Hz, over the second half of the run. */
  rate: number;
  /** Mean coefficient of variation of inter-spike intervals, neurons with at least 3 spikes. */
  cv: number;
}

/**
 * Current-based LIF neurons (tau 20 ms, threshold 20 mV, reset 10 mV, 2 ms refractory)
 * receiving fixed-in-degree random connections and a Poisson external drive, as in
 * Brunel's 2000 model. Each spike causes a jump of J (excitatory) or -g J (inhibitory)
 * in the target potential after `delay`. The external drive per neuron has rate
 * eta * nu_thr with nu_thr = theta / (J * C_E * tau).
 */
export function brunelRaster(p: BrunelParams = BRUNEL_MINI): Raster {
  const rand = mulberry32(p.seed);
  const n = p.nE + p.nI;
  const cI = Math.max(1, Math.round(p.cE / 4));
  const tau = 20;
  const theta = 20;
  const vr = 10;
  const tRef = 2;
  // Targets: for each source, the list of neurons it drives (random in-degree fixed per target).
  const targets: number[][] = Array.from({ length: n }, () => []);
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < p.cE; k++) targets[Math.floor(rand() * p.nE)]!.push(i);
    for (let k = 0; k < cI; k++) targets[p.nE + Math.floor(rand() * p.nI)]!.push(i);
  }
  const nuThr = theta / (p.J * p.cE * tau); // per ms
  const extPerStep = p.eta * nuThr * p.cE * p.dt; // expected external spikes per neuron per step
  const delaySteps = Math.round(p.delay / p.dt);
  const ring = Array.from({ length: delaySteps + 1 }, () => new Float64Array(n));
  const V = new Float64Array(n);
  const ref = new Int32Array(n);
  for (let i = 0; i < n; i++) V[i] = rand() * theta;
  const decay = Math.exp(-p.dt / tau);
  const steps = Math.round(p.T / p.dt);
  const spikes: [number, number][] = [];
  const refSteps = Math.round(tRef / p.dt);
  const poisson = (lambda: number) => {
    // Knuth for small lambda.
    const L = Math.exp(-lambda);
    let k = 0;
    let pr = 1;
    do {
      k++;
      pr *= rand();
    } while (pr > L);
    return k - 1;
  };
  for (let step = 0; step < steps; step++) {
    const slot = ring[step % ring.length]!;
    for (let i = 0; i < n; i++) {
      if (ref[i]! > 0) {
        ref[i]!--;
        V[i] = vr;
        slot[i] = 0;
        continue;
      }
      V[i] = V[i]! * decay + slot[i]! + p.J * poisson(extPerStep);
      slot[i] = 0;
      if (V[i]! >= theta) {
        V[i] = vr;
        ref[i] = refSteps;
        spikes.push([step * p.dt, i]);
        const inh = i >= p.nE;
        const w = inh ? -p.g * p.J : p.J;
        const land = ring[(step + delaySteps) % ring.length]!;
        for (const j of targets[i]!) land[j]! += w;
      }
    }
  }
  const half = p.T / 2;
  const late = spikes.filter(([t]) => t >= half);
  const rate = late.length / n / (half / 1000);
  const isis = new Map<number, number[]>();
  for (const [t, i] of late) (isis.get(i) ?? isis.set(i, []).get(i)!).push(t);
  const cvs: number[] = [];
  for (const ts of isis.values()) {
    if (ts.length < 4) continue;
    const d = ts.slice(1).map((x, k) => x - ts[k]!);
    const mean = d.reduce((a, b) => a + b, 0) / d.length;
    const varr = d.reduce((a, b) => a + (b - mean) ** 2, 0) / d.length;
    cvs.push(Math.sqrt(varr) / mean);
  }
  const cv = cvs.length ? cvs.reduce((a, b) => a + b, 0) / cvs.length : NaN;
  return { spikes, nE: p.nE, n, T: p.T, rate, cv };
}

/* ── Izhikevich ───────────────────────────────────────────────────────────── */

export interface IzhikevichKind {
  id: 'rs' | 'ib' | 'ch' | 'fs';
  a: number;
  b: number;
  c: number;
  d: number;
}

/** Four of the parameter sets in Izhikevich (2003): regular spiking, intrinsically bursting, chattering, fast spiking. */
export const IZHIKEVICH_KINDS: readonly IzhikevichKind[] = [
  { id: 'rs', a: 0.02, b: 0.2, c: -65, d: 8 },
  { id: 'ib', a: 0.02, b: 0.2, c: -55, d: 4 },
  { id: 'ch', a: 0.02, b: 0.2, c: -50, d: 2 },
  { id: 'fs', a: 0.1, b: 0.2, c: -65, d: 2 },
];

/** Steps the two-variable model (forward Euler at 0.25 ms in two half steps for v, as in the paper's listing) under constant current. */
export function izhikevichTrace(k: IzhikevichKind, I = 10, T = 200): { t: number[]; v: number[] } {
  let v = -65;
  let u = k.b * v;
  const t: number[] = [];
  const out: number[] = [];
  const dt = 0.5;
  for (let i = 0; i <= T / dt; i++) {
    for (let s = 0; s < 2; s++) v += 0.5 * dt * (0.04 * v * v + 5 * v + 140 - u + I);
    u += dt * k.a * (k.b * v - u);
    if (v >= 30) {
      t.push(i * dt);
      out.push(30);
      v = k.c;
      u += k.d;
    } else {
      t.push(i * dt);
      out.push(v);
    }
  }
  return { t, v: out };
}
