/**
 * What the instrument's screen draws for each of its five modules: a trace over a graticule, built from the same
 * formulas the readouts use (itr.ts, signal.ts, stats.ts, kalman.ts). Pure: the canvas only paints what this returns,
 * and a test reads the numbers.
 */
import { bitsPerMinute } from './itr';
import { kalmanDemo } from './kalman';
import { aliasFrequency, thermalNoiseVrms } from './signal';
import { chanceThreshold } from './stats';

export const SCOPE_POINTS = 240;

export type ModuleId = 'itr' | 'nyq' | 'noise' | 'chance' | 'dec';

export interface Cursor {
  /** 0 to 1 along the x axis. */
  at: number;
  label: string;
}

export interface Scene {
  id: ModuleId;
  /** Unit on x, y: written under and beside the screen. */
  xUnit: string;
  yUnit: string;
  /** Labelled ticks along x, each 0 to 1. */
  xTicks: { at: number; label: string }[];
  /** The trace the waterfall keeps, 0 to 1 per point. */
  main: Float32Array;
  /** A second trace drawn dashed (truth, the alias, naive chance), or null. */
  ref: Float32Array | null;
  cursors: Cursor[];
}

export interface Params {
  itr: { n: number; p: number; secs: number };
  nyq: { fs: number; f: number };
  noise: { r: number; temp: number; bw: number };
  chance: { n: number; k: number };
  dec: { units: number };
}

const grid = (fn: (u: number) => number) => {
  const out = new Float32Array(SCOPE_POINTS);
  for (let i = 0; i < SCOPE_POINTS; i++) out[i] = Math.min(1, Math.max(0, fn(i / (SCOPE_POINTS - 1))));
  return out;
};

const stick = (centre: number, width: number) => (u: number) => Math.exp(-(((u - centre) / width) ** 2));

function logFactorials(n: number): Float64Array {
  const lf = new Float64Array(n + 1);
  for (let i = 1; i <= n; i++) lf[i] = lf[i - 1]! + Math.log(i);
  return lf;
}

function itr(p: Params['itr']): Scene {
  const top = Math.max(bitsPerMinute(p.n, 1, p.secs), 1e-9);
  return {
    id: 'itr',
    xUnit: 'P',
    yUnit: 'bit/min',
    xTicks: [0, 0.25, 0.5, 0.75, 1].map((at) => ({ at, label: `${Math.round(at * 100)}%` })),
    main: grid((u) => bitsPerMinute(p.n, u, p.secs) / top),
    ref: null,
    cursors: [{ at: p.p, label: `P ${Math.round(p.p * 100)}%` }],
  };
}

function nyq(p: Params['nyq']): Scene {
  const span = 20;
  const alias = aliasFrequency(p.f, p.fs);
  const floor = (u: number) => 0.04 + 0.02 * Math.sin(u * 90);
  const tone = stick(Math.min(p.f / span, 1), 0.006);
  const folded = stick(alias / span, 0.006);
  return {
    id: 'nyq',
    xUnit: 'kHz',
    yUnit: 'a.u.',
    xTicks: [0, 5, 10, 15, 20].map((v) => ({ at: v / span, label: String(v) })),
    main: grid((u) => floor(u) + 0.9 * folded(u)),
    ref: grid((u) => floor(u) + 0.7 * tone(u)),
    cursors: [{ at: Math.min(p.fs / 2 / span, 1), label: 'fs/2' }],
  };
}

function noise(p: Params['noise']): Scene {
  const span = 20_000;
  const v = (bw: number) => thermalNoiseVrms(p.r * 1e3, p.temp, bw);
  const top = Math.max(v(span), 1e-30);
  return {
    id: 'noise',
    xUnit: 'kHz',
    yUnit: 'µV rms',
    xTicks: [0, 5, 10, 15, 20].map((k) => ({ at: k / 20, label: String(k) })),
    main: grid((u) => v(u * span) / top),
    ref: null,
    cursors: [{ at: Math.min((p.bw * 1e3) / span, 1), label: `Δf ${p.bw} kHz` }],
  };
}

function chance(p: Params['chance']): Scene {
  const p0 = 1 / p.k;
  const thr = chanceThreshold(p.n, p.k);
  const sd = Math.sqrt((p0 * (1 - p0)) / p.n);
  const lo = Math.max(0, p0 - 4 * sd);
  const hi = Math.min(1, Math.max(thr + 3 * sd, p0 + 5 * sd));
  const lf = logFactorials(p.n);
  const pmf = (acc: number) => {
    const k = Math.round(acc * p.n);
    return Math.exp(lf[p.n]! - lf[k]! - lf[p.n - k]! + k * Math.log(p0) + (p.n - k) * Math.log(1 - p0));
  };
  const raw = Array.from({ length: SCOPE_POINTS }, (_, i) => pmf(lo + (i / (SCOPE_POINTS - 1)) * (hi - lo)));
  const top = Math.max(...raw, 1e-12);
  const at = (acc: number) => (acc - lo) / (hi - lo);
  const main = new Float32Array(raw.map((r) => r / top));
  const ticks = [0, 1, 2, 3, 4].map((i) => lo + ((hi - lo) * i) / 4);
  return {
    id: 'chance',
    xUnit: '%',
    yUnit: 'P(k)',
    xTicks: ticks.map((v) => ({ at: at(v), label: `${Math.round(v * 100)}` })),
    main,
    ref: null,
    cursors: [
      { at: Math.min(1, Math.max(0, at(p0))), label: `1/${p.k}` },
      { at: Math.min(1, Math.max(0, at(thr))), label: `p<.05 ${(thr * 100).toFixed(1)}%` },
    ],
  };
}

function dec(p: Params['dec']): Scene {
  const d = kalmanDemo(3, p.units);
  const m = Math.max(...Array.from(d.truth, Math.abs), ...Array.from(d.decoded, Math.abs), 1e-9);
  const at = (a: Float64Array) => grid((u) => 0.5 + (a[Math.round(u * (a.length - 1))]! / m) * 0.45);
  const secs = d.truth.length * d.dt;
  return {
    id: 'dec',
    xUnit: 's',
    yUnit: 'velocity',
    xTicks: [0, 0.25, 0.5, 0.75, 1].map((u) => ({ at: u, label: (u * secs).toFixed(0) })),
    main: at(d.decoded),
    ref: at(d.truth),
    cursors: [],
  };
}

export function buildScene(id: ModuleId, p: Params): Scene {
  switch (id) {
    case 'itr':
      return itr(p.itr);
    case 'nyq':
      return nyq(p.nyq);
    case 'noise':
      return noise(p.noise);
    case 'chance':
      return chance(p.chance);
    case 'dec':
      return dec(p.dec);
  }
}
