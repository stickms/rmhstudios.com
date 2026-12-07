/**
 * The curves behind the model datasheets (`/adaptive-intelligence/models/$model`) and the oscilloscope rack
 * (`/adaptive-intelligence/models`): the characteristic curves of each model, computed from its own equations. Pure and
 * deterministic, like `neuro.ts`, whose integrators and constants it builds on.
 */
import { add, alphaBeta, hhDeriv, hhRest } from './neuro';
import type { Hh, HhRun, IzhikevichKind } from './neuro';

/* ── Hodgkin-Huxley ───────────────────────────────────────────────────────── */

/** Steady-state gating and time constants of the squid-axon model at membrane potential `v` (mV). */
export function hhGating(v: number) {
  const { am, bm, ah, bh, an, bn } = alphaBeta(v);
  return {
    mInf: am / (am + bm),
    hInf: ah / (ah + bh),
    nInf: an / (an + bn),
    tauM: 1 / (am + bm),
    tauH: 1 / (ah + bh),
    tauN: 1 / (an + bn),
  };
}

export interface HhGates extends HhRun {
  m: number[];
  h: number[];
  n: number[];
}

/** The HH neuron under constant current with its gating variables kept: RK4, thinned to about 0.1 ms. */
export function hhGates(I = 10, T = 40, dt = 0.025): HhGates {
  let s = hhRest();
  const steps = Math.round(T / dt);
  const every = Math.max(1, Math.round(0.1 / dt));
  const out: HhGates = { t: [], v: [], m: [], h: [], n: [], spikes: [] };
  for (let i = 0; i <= steps; i++) {
    if (i % every === 0) {
      out.t.push(i * dt);
      out.v.push(s[0]);
      out.m.push(s[1]);
      out.h.push(s[2]);
      out.n.push(s[3]);
    }
    const k1 = hhDeriv(s, I);
    const k2 = hhDeriv(add(s, k1, dt / 2), I);
    const k3 = hhDeriv(add(s, k2, dt / 2), I);
    const k4 = hhDeriv(add(s, k3, dt), I);
    const q = (j: 0 | 1 | 2 | 3) => s[j] + (dt / 6) * (k1[j] + 2 * k2[j] + 2 * k3[j] + k4[j]);
    const next: Hh = [q(0), q(1), q(2), q(3)];
    if (s[0] < 0 && next[0] >= 0) out.spikes.push((i + (0 - s[0]) / (next[0] - s[0])) * dt);
    s = next;
  }
  return out;
}

/* ── Izhikevich ───────────────────────────────────────────────────────────── */

/** The Izhikevich trace with the recovery variable kept, and the two nullclines of the phase plane at current `I`. */
export function izhikevichPhase(k: IzhikevichKind, I = 10, T = 200) {
  let v = -65;
  let u = k.b * v;
  const vs: number[] = [];
  const us: number[] = [];
  const dt = 0.5;
  for (let i = 0; i <= T / dt; i++) {
    for (let s = 0; s < 2; s++) v += 0.5 * dt * (0.04 * v * v + 5 * v + 140 - u + I);
    u += dt * k.a * (k.b * v - u);
    if (v >= 30) {
      vs.push(30);
      us.push(u);
      v = k.c;
      u += k.d;
    }
    vs.push(v);
    us.push(u);
  }
  const grid = Array.from({ length: 41 }, (_, i) => -80 + i * 2.5);
  return {
    v: vs,
    u: us,
    vNullcline: grid.map((x) => [x, 0.04 * x * x + 5 * x + 140 + I] as const),
    uNullcline: grid.map((x) => [x, k.b * x] as const),
  };
}

/* ── two compartments ─────────────────────────────────────────────────────── */

export interface TwoCompartmentParams {
  /** Capacitances, pF. */
  cS: number;
  cD: number;
  /** Leak conductances and the coupling between the compartments, nS. */
  gLs: number;
  gLd: number;
  gC: number;
  vRest: number;
  vTh: number;
  vReset: number;
  tRef: number;
}

/**
 * A soma with a LIF spike rule joined by a coupling conductance to one passive dendritic compartment: the smallest
 * model of a neuron with structure. Current injected into the dendrite reaches the soma through the coupling, so the
 * dendrite charges first and the soma lags and is smoother.
 */
export const TWO_COMPARTMENT: TwoCompartmentParams = {
  cS: 200,
  cD: 400,
  gLs: 10,
  gLd: 10,
  gC: 20,
  vRest: -70,
  vTh: -50,
  vReset: -70,
  tRef: 2,
};

/** The dendritic current (pA) at which the steady soma potential just reaches threshold. */
export function twoCompartmentRheobase(p: TwoCompartmentParams = TWO_COMPARTMENT): number {
  // Soma balance: gLs x + gC (x - y) = 0. Dendrite: gLd y + gC (y - x) = I. Threshold: x = vTh - vRest.
  const x = p.vTh - p.vRest;
  const y = (x * (p.gLs + p.gC)) / p.gC;
  return p.gLd * y + p.gC * (y - x);
}

export interface TwoCompartmentRun {
  t: number[];
  soma: number[];
  dendrite: number[];
  spikes: number[];
}

/** Integrates both compartments (forward Euler, 0.05 ms; pF and nS give ms) for `iD` pA into the dendrite. */
export function twoCompartmentRun(iD: number, T = 200, p: TwoCompartmentParams = TWO_COMPARTMENT): TwoCompartmentRun {
  const dt = 0.05;
  let vs = p.vRest;
  let vd = p.vRest;
  let ref = 0;
  const out: TwoCompartmentRun = { t: [], soma: [], dendrite: [], spikes: [] };
  const steps = Math.round(T / dt);
  for (let i = 0; i <= steps; i++) {
    if (i % 10 === 0) {
      out.t.push(i * dt);
      out.soma.push(vs);
      out.dendrite.push(vd);
    }
    const dVd = (-p.gLd * (vd - p.vRest) + p.gC * (vs - vd) + iD) / p.cD;
    const dVs = (-p.gLs * (vs - p.vRest) + p.gC * (vd - vs)) / p.cS;
    vd += dt * dVd;
    if (ref > 0) {
      ref -= dt;
      vs = p.vReset;
      continue;
    }
    vs += dt * dVs;
    if (vs >= p.vTh) {
      out.spikes.push(i * dt);
      vs = p.vReset;
      ref = p.tRef;
    }
  }
  return out;
}

/* ── rate model ───────────────────────────────────────────────────────────── */

export interface RateParams {
  /** Time constant, ms. */
  tau: number;
  /** Maximum rate, Hz. */
  rMax: number;
  /** Half-activation input, and its width. */
  theta: number;
  width: number;
  /** Recurrent coupling: input per Hz of the population's own rate. */
  w: number;
}

/** One excitatory population with self-coupling and a logistic transfer function, with enough gain to be bistable. */
export const RATE_DEFAULTS: RateParams = { tau: 10, rMax: 100, theta: 20, width: 5, w: 0.4 };

/** The transfer function phi(x), Hz. */
export const ratePhi = (x: number, p: RateParams = RATE_DEFAULTS) => p.rMax / (1 + Math.exp(-(x - p.theta) / p.width));

/** Fixed points of tau dr/dt = -r + phi(w r + h): roots of phi(w r + h) - r on [0, rMax], with their stability. */
export function rateFixedPoints(h: number, p: RateParams = RATE_DEFAULTS): { r: number; stable: boolean }[] {
  const g = (r: number) => ratePhi(p.w * r + h, p) - r;
  const roots: { r: number; stable: boolean }[] = [];
  const N = 1000;
  let prev = g(0);
  for (let i = 1; i <= N; i++) {
    const r1 = (i / N) * p.rMax;
    const cur = g(r1);
    if (prev * cur < 0 || (cur === 0 && prev !== 0)) {
      let lo = ((i - 1) / N) * p.rMax;
      let hi = r1;
      for (let k = 0; k < 40; k++) {
        const mid = (lo + hi) / 2;
        if (g(lo) * g(mid) <= 0) hi = mid;
        else lo = mid;
      }
      const r = (lo + hi) / 2;
      // A root is stable where g crosses from positive to negative.
      roots.push({ r, stable: (g(r + 0.01) - g(r - 0.01)) / 0.02 < 0 });
    }
    prev = cur;
  }
  return roots;
}

/** r(t) from an initial rate under constant external input `h`: forward Euler at 0.5 ms. */
export function rateTrace(h: number, r0 = 0, T = 200, p: RateParams = RATE_DEFAULTS) {
  const dt = 0.5;
  let r = r0;
  const t: number[] = [];
  const out: number[] = [];
  for (let i = 0; i <= T / dt; i++) {
    t.push(i * dt);
    out.push(r);
    r += (dt / p.tau) * (-r + ratePhi(p.w * r + h, p));
  }
  return { t, r: out };
}
