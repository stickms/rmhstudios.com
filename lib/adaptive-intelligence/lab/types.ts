/**
 * The brain lab's composition: what a reader builds in Compose and what a preset, a saved file and a share link hold.
 * Plain data, versioned, and validated on the way in (`parseComposition`), because a file or a link is untrusted.
 *
 * Units. Membrane potential is in mV and every synaptic weight is the jump (mV) one spike makes in its target, for all
 * three models, so a weight means the same thing whatever the target is. The sign of a weight comes from the source
 * population (Dale's principle): an inhibitory population's spikes subtract.
 */
import { IZHIKEVICH_KINDS } from '../neuro';
import type { IzhikevichKind } from '../neuro';

export type NeuronModel = 'lif' | 'izh' | 'rate';
export type PopKind = 'exc' | 'inh';

/**
 * Izhikevich's named firing types. The first four come from `neuro.ts`; low-threshold spiking, thalamocortical and
 * resonator are the three further parameter sets of Izhikevich (2003), Fig. 2, which the thalamocortical presets need.
 */
export type IzhType = IzhikevichKind['id'] | 'lts' | 'tc' | 'rz';
export const IZH_TYPES: readonly { id: IzhType; a: number; b: number; c: number; d: number }[] = [
  ...IZHIKEVICH_KINDS,
  { id: 'lts', a: 0.02, b: 0.25, c: -65, d: 2 },
  { id: 'tc', a: 0.02, b: 0.25, c: -65, d: 0.05 },
  { id: 'rz', a: 0.1, b: 0.26, c: -65, d: 2 },
];

/** A repeating pulse of extra Poisson input: on for `duration` ms every `period` ms, from `start`. */
export interface Pulse {
  rate: number;
  start: number;
  period: number;
  duration: number;
}

export interface Population {
  id: string;
  name: string;
  kind: PopKind;
  model: NeuronModel;
  /** Used when `model` is 'izh'. */
  izh: IzhType;
  size: number;
  /** Membrane noise: the standard deviation of a Gaussian current, in mV per square root of a millisecond. */
  noise: number;
  /** Background Poisson drive per cell, Hz, each event a jump of `driveWeight` mV. */
  drive: number;
  driveWeight: number;
  /** An optional repeating stimulus on top of the drive (a touch, an odour, a flash). */
  pulse: Pulse | null;
  /** Position in the diagram, 0 to 1 on each axis. */
  x: number;
  y: number;
}

export interface Projection {
  id: string;
  from: string;
  to: string;
  /** Connection probability for each source-target pair. */
  p: number;
  /** Magnitude of the jump, mV; the sign is the source's. */
  weight: number;
  /** Conduction delay, ms. */
  delay: number;
  /** Pair-based STDP on this projection. */
  plastic: boolean;
}

export interface Stdp {
  /** Potentiation and depression amplitudes, as fractions of `wMax` per pairing. */
  aPlus: number;
  aMinus: number;
  /** Trace time constants, ms. */
  tauPlus: number;
  tauMinus: number;
  /** Upper bound of a plastic weight, as a multiple of the projection's starting weight. */
  wMaxScale: number;
}

export interface NetworkNoise {
  /** Probability that a spike fails to cross one synapse. */
  failure: number;
  /** Each spike arrives up to this many ms late, uniformly at random. */
  jitter: number;
}

export interface Composition {
  version: 1;
  name: string;
  seed: number;
  populations: Population[];
  projections: Projection[];
  noise: NetworkNoise;
  stdp: Stdp;
}

/* ── limits: what a file or link may ask for ─────────────────────────────── */

export const LIMITS = {
  populations: 24,
  projections: 96,
  cellsPerPopulation: 20_000,
  cells: 50_000,
  /** Expected synapses; the build refuses a composition over this. */
  synapses: 6_000_000,
  delay: 20,
  weight: 40,
  drive: 20_000,
  noise: 10,
  jitter: 10,
  nameLength: 40,
} as const;

/** The kernel's fixed step, ms. */
export const DT = 0.5;

export const DEFAULT_STDP: Stdp = { aPlus: 0.01, aMinus: 0.0105, tauPlus: 20, tauMinus: 20, wMaxScale: 2 };
export const DEFAULT_NOISE: NetworkNoise = { failure: 0, jitter: 0 };

export function expectedSynapses(c: Composition): number {
  const size = new Map(c.populations.map((p) => [p.id, p.size]));
  let n = 0;
  for (const pr of c.projections) n += (size.get(pr.from) ?? 0) * (size.get(pr.to) ?? 0) * pr.p;
  return n;
}

export function totalCells(c: Composition): number {
  return c.populations.reduce((a, p) => a + p.size, 0);
}

/* ── validation ──────────────────────────────────────────────────────────── */

const num = (v: unknown, lo: number, hi: number, dflt: number): number => {
  const n = typeof v === 'number' && Number.isFinite(v) ? v : dflt;
  return n < lo ? lo : n > hi ? hi : n;
};
const str = (v: unknown, dflt: string, max: number): string =>
  typeof v === 'string' ? stripControl(v).slice(0, max) : dflt;
/** Drops control characters (below U+0020) from a name read from a file or a link. */
function stripControl(s: string): string {
  let out = '';
  for (const ch of s) if (ch.charCodeAt(0) >= 0x20) out += ch;
  return out;
}
const ID = /^[a-z0-9-]{1,24}$/i;

/**
 * Reads untrusted JSON into a valid composition, clamping every number into range and dropping what cannot be
 * repaired (a projection to a population that is not there). Returns null when nothing usable remains.
 */
export function parseComposition(raw: unknown): Composition | null {
  if (!raw || typeof raw !== 'object') return null;
  const o = raw as Record<string, unknown>;
  if (!Array.isArray(o.populations)) return null;
  const pops: Population[] = [];
  const ids = new Set<string>();
  let cells = 0;
  for (const r of o.populations.slice(0, LIMITS.populations)) {
    if (!r || typeof r !== 'object') continue;
    const p = r as Record<string, unknown>;
    const id = typeof p.id === 'string' && ID.test(p.id) && !ids.has(p.id) ? p.id : `p${pops.length + 1}`;
    if (ids.has(id)) continue;
    const size = Math.round(num(p.size, 1, LIMITS.cellsPerPopulation, 100));
    if (cells + size > LIMITS.cells) break;
    cells += size;
    ids.add(id);
    const izh = IZH_TYPES.some((k) => k.id === p.izh) ? (p.izh as IzhType) : 'rs';
    const pulseRaw = p.pulse && typeof p.pulse === 'object' ? (p.pulse as Record<string, unknown>) : null;
    pops.push({
      id,
      name: str(p.name, id, LIMITS.nameLength) || id,
      kind: p.kind === 'inh' ? 'inh' : 'exc',
      model: p.model === 'izh' || p.model === 'rate' ? p.model : 'lif',
      izh,
      size,
      noise: num(p.noise, 0, LIMITS.noise, 0),
      drive: num(p.drive, 0, LIMITS.drive, 0),
      driveWeight: num(p.driveWeight, 0, LIMITS.weight, 0.5),
      pulse: pulseRaw
        ? {
            rate: num(pulseRaw.rate, 0, LIMITS.drive, 0),
            start: num(pulseRaw.start, 0, 60_000, 0),
            period: num(pulseRaw.period, 10, 60_000, 1000),
            duration: num(pulseRaw.duration, 1, 60_000, 100),
          }
        : null,
      x: num(p.x, 0, 1, 0.5),
      y: num(p.y, 0, 1, 0.5),
    });
  }
  if (!pops.length) return null;
  const projs: Projection[] = [];
  const pids = new Set<string>();
  if (Array.isArray(o.projections)) {
    for (const r of o.projections.slice(0, LIMITS.projections)) {
      if (!r || typeof r !== 'object') continue;
      const p = r as Record<string, unknown>;
      if (typeof p.from !== 'string' || typeof p.to !== 'string' || !ids.has(p.from) || !ids.has(p.to)) continue;
      const id = typeof p.id === 'string' && ID.test(p.id) && !pids.has(p.id) ? p.id : `c${projs.length + 1}`;
      if (pids.has(id)) continue;
      pids.add(id);
      projs.push({
        id,
        from: p.from,
        to: p.to,
        p: num(p.p, 0, 1, 0.1),
        weight: num(p.weight, 0, LIMITS.weight, 1),
        delay: num(p.delay, DT, LIMITS.delay, 1.5),
        plastic: p.plastic === true,
      });
    }
  }
  const nz = o.noise && typeof o.noise === 'object' ? (o.noise as Record<string, unknown>) : {};
  const sd = o.stdp && typeof o.stdp === 'object' ? (o.stdp as Record<string, unknown>) : {};
  const c: Composition = {
    version: 1,
    name: str(o.name, 'Untitled', 60) || 'Untitled',
    seed: Math.round(num(o.seed, 0, 2 ** 31 - 1, 1)),
    populations: pops,
    projections: projs,
    noise: { failure: num(nz.failure, 0, 0.95, 0), jitter: num(nz.jitter, 0, LIMITS.jitter, 0) },
    stdp: {
      aPlus: num(sd.aPlus, 0, 0.2, DEFAULT_STDP.aPlus),
      aMinus: num(sd.aMinus, 0, 0.2, DEFAULT_STDP.aMinus),
      tauPlus: num(sd.tauPlus, 1, 100, DEFAULT_STDP.tauPlus),
      tauMinus: num(sd.tauMinus, 1, 100, DEFAULT_STDP.tauMinus),
      wMaxScale: num(sd.wMaxScale, 1, 10, DEFAULT_STDP.wMaxScale),
    },
  };
  // Drop projections until the expected synapse count fits.
  while (c.projections.length && expectedSynapses(c) > LIMITS.synapses) c.projections.pop();
  return c;
}

/* ── share links: the composition as base64url JSON in the hash ───────────── */

export const HASH_KEY = 'brain=';

export function encodeComposition(c: Composition): string {
  const bytes = new TextEncoder().encode(JSON.stringify(c));
  let bin = '';
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]!);
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

export function decodeComposition(s: string): Composition | null {
  try {
    if (s.length > 200_000) return null;
    const b64 = s.replace(/-/g, '+').replace(/_/g, '/');
    const bin = atob(b64 + '='.repeat((4 - (b64.length % 4)) % 4));
    const bytes = Uint8Array.from(bin, (ch) => ch.charCodeAt(0));
    return parseComposition(JSON.parse(new TextDecoder().decode(bytes)));
  } catch {
    return null;
  }
}
