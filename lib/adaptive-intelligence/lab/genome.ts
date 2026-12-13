/**
 * The genome of an Evolve agent and the mutations that change it. A genome lists hidden neurons and connections; the
 * six sensors and two motors are fixed (Braitenberg's vehicles are the starting body: two eyes for each cue, a motor on
 * each side). Connection weights are magnitudes; the sign comes from the source neuron's kind, as in Compose.
 *
 * Mutations add, remove and reweight neurons and connections (the add-neuron split is NEAT's, Stanley & Miikkulainen
 * 2002), flip a neuron between excitatory and inhibitory, nudge biases, and duplicate a whole module: every hidden
 * neuron that shares a module id is copied with its internal wiring and its inputs and outputs, the way a duplicated
 * gene leaves a spare copy free to diverge (Ohno 1970). Reproduction is asexual: a copy with mutations.
 *
 * Every mutation keeps the genome valid (`isValidGenome`); the tests hold that over long random sequences.
 */
import { clamp } from '@/lib/core/math';

export const SENSORS = ['food-l', 'food-r', 'pred-l', 'pred-r', 'light-l', 'light-r'] as const;
export const MOTORS = ['motor-l', 'motor-r'] as const;
export const N_IN = SENSORS.length;
export const N_OUT = MOTORS.length;
/** Ids below this are the fixed sensors (0 to 5) and motors (6, 7); hidden neurons take ids from here up. */
export const FIRST_HIDDEN = N_IN + N_OUT;
export const MAX_HIDDEN = 40;
export const MAX_CONNS = 320;
export const W_MAX = 3;
export const BIAS_RANGE: readonly [number, number] = [-1, 2];

export interface NeuronGene {
  id: number;
  kind: 'exc' | 'inh';
  /** The resting drive in threshold units: above 1 the neuron fires on its own. */
  bias: number;
  /** Neurons that share a module are duplicated together. */
  module: number;
}

export interface ConnGene {
  from: number;
  to: number;
  w: number;
}

export interface Genome {
  hidden: NeuronGene[];
  motorBias: [number, number];
  conns: ConnGene[];
  nextId: number;
  nextModule: number;
  /** Module duplications in this genome's line of descent. */
  duplications: number;
}

export interface MutationRates {
  /** Scales every probability below; 1 is the default. */
  rate: number;
}

const isSensor = (id: number) => id >= 0 && id < N_IN;
const isMotor = (id: number) => id >= N_IN && id < FIRST_HIDDEN;

export function cloneGenome(g: Genome): Genome {
  return {
    hidden: g.hidden.map((h) => ({ ...h })),
    motorBias: [g.motorBias[0], g.motorBias[1]],
    conns: g.conns.map((c) => ({ ...c })),
    nextId: g.nextId,
    nextModule: g.nextModule,
    duplications: g.duplications,
  };
}

/** A first genome: no hidden neurons, a few random sensor-to-motor connections, motors that idle forward. */
export function randomGenome(rand: () => number): Genome {
  const g: Genome = {
    hidden: [],
    motorBias: [0.9 + rand() * 0.5, 0.9 + rand() * 0.5],
    conns: [],
    nextId: FIRST_HIDDEN,
    nextModule: 1,
    duplications: 0,
  };
  const k = 2 + Math.floor(rand() * 3);
  for (let i = 0; i < k; i++) addConnection(g, rand);
  return g;
}

function sources(g: Genome): number[] {
  return [...SENSORS.map((_, i) => i), ...g.hidden.map((h) => h.id)];
}
function targets(g: Genome): number[] {
  return [...MOTORS.map((_, i) => N_IN + i), ...g.hidden.map((h) => h.id)];
}
const pick = <T>(xs: readonly T[], rand: () => number): T => xs[Math.floor(rand() * xs.length)]!;

export function addConnection(g: Genome, rand: () => number): boolean {
  if (g.conns.length >= MAX_CONNS) return false;
  const from = sources(g);
  const to = targets(g);
  for (let tries = 0; tries < 12; tries++) {
    const a = pick(from, rand);
    const b = pick(to, rand);
    if (a === b || g.conns.some((c) => c.from === a && c.to === b)) continue;
    g.conns.push({ from: a, to: b, w: 0.2 + rand() * 1.3 });
    return true;
  }
  return false;
}

/** NEAT's split: a connection a to b becomes a to new to b, the new neuron joining a neighbour's module. */
export function addNeuron(g: Genome, rand: () => number): boolean {
  if (g.hidden.length >= MAX_HIDDEN || !g.conns.length || g.conns.length + 1 > MAX_CONNS) return false;
  const i = Math.floor(rand() * g.conns.length);
  const c = g.conns[i]!;
  const near = g.hidden.find((h) => h.id === c.from) ?? g.hidden.find((h) => h.id === c.to);
  const module = near && rand() < 0.7 ? near.module : g.nextModule++;
  const id = g.nextId++;
  g.hidden.push({ id, kind: rand() < 0.8 ? 'exc' : 'inh', bias: rand() * 0.6, module });
  g.conns.splice(i, 1, { from: c.from, to: id, w: 1.2 }, { from: id, to: c.to, w: c.w });
  return true;
}

export function removeNeuron(g: Genome, rand: () => number): boolean {
  if (!g.hidden.length) return false;
  const h = pick(g.hidden, rand);
  g.hidden = g.hidden.filter((x) => x !== h);
  g.conns = g.conns.filter((c) => c.from !== h.id && c.to !== h.id);
  return true;
}

export function removeConnection(g: Genome, rand: () => number): boolean {
  if (!g.conns.length) return false;
  g.conns.splice(Math.floor(rand() * g.conns.length), 1);
  return true;
}

/** Copies one module: its neurons, the wiring among them, and every connection into or out of it. */
export function duplicateModule(g: Genome, rand: () => number): boolean {
  if (!g.hidden.length) return false;
  const module = pick(g.hidden, rand).module;
  const members = g.hidden.filter((h) => h.module === module);
  if (g.hidden.length + members.length > MAX_HIDDEN) return false;
  const touching = g.conns.filter((c) => members.some((m) => m.id === c.from || m.id === c.to));
  // A connection between two members is copied once, between the copies; one with a single member end is copied
  // once, from or to the copy.
  if (g.conns.length + touching.length > MAX_CONNS) return false;
  const copyOf = new Map<number, number>();
  const newModule = g.nextModule++;
  for (const m of members) {
    const id = g.nextId++;
    copyOf.set(m.id, id);
    g.hidden.push({ id, kind: m.kind, bias: m.bias, module: newModule });
  }
  for (const c of touching) {
    const from = copyOf.get(c.from) ?? c.from;
    const to = copyOf.get(c.to) ?? c.to;
    if (from === to || g.conns.some((x) => x.from === from && x.to === to)) continue;
    g.conns.push({ from, to, w: clamp(c.w * (0.9 + rand() * 0.2), 0, W_MAX) });
  }
  g.duplications++;
  return true;
}

/** A Gaussian draw from two uniforms (Box and Muller). */
function normal(rand: () => number): number {
  return Math.sqrt(-2 * Math.log(Math.max(rand(), 1e-12))) * Math.cos(2 * Math.PI * rand());
}

/** One round of mutation, in place. Each kind of change happens with its own probability, scaled by `rate`. */
export function mutate(g: Genome, rand: () => number, rates: MutationRates = { rate: 1 }): Genome {
  const r = rates.rate;
  for (const c of g.conns) {
    if (rand() < 0.25 * r) c.w = clamp(c.w + normal(rand) * 0.3, 0, W_MAX);
  }
  for (const h of g.hidden) {
    if (rand() < 0.1 * r) h.bias = clamp(h.bias + normal(rand) * 0.2, BIAS_RANGE[0], BIAS_RANGE[1]);
    if (rand() < 0.02 * r) h.kind = h.kind === 'exc' ? 'inh' : 'exc';
  }
  for (let k = 0; k < 2; k++) {
    if (rand() < 0.15 * r) g.motorBias[k] = clamp(g.motorBias[k]! + normal(rand) * 0.15, BIAS_RANGE[0], BIAS_RANGE[1]);
  }
  if (rand() < 0.3 * r) addConnection(g, rand);
  if (rand() < 0.12 * r) removeConnection(g, rand);
  if (rand() < 0.08 * r) addNeuron(g, rand);
  if (rand() < 0.03 * r) removeNeuron(g, rand);
  if (rand() < 0.02 * r) duplicateModule(g, rand);
  return g;
}

export function isValidGenome(g: Genome): boolean {
  const ids = new Set<number>();
  if (g.hidden.length > MAX_HIDDEN || g.conns.length > MAX_CONNS) return false;
  for (const h of g.hidden) {
    if (h.id < FIRST_HIDDEN || h.id >= g.nextId || ids.has(h.id)) return false;
    if (!Number.isFinite(h.bias) || h.bias < BIAS_RANGE[0] || h.bias > BIAS_RANGE[1]) return false;
    if (h.kind !== 'exc' && h.kind !== 'inh') return false;
    if (!(h.module >= 1 && h.module < g.nextModule)) return false;
    ids.add(h.id);
  }
  if (!g.motorBias.every((b) => Number.isFinite(b) && b >= BIAS_RANGE[0] && b <= BIAS_RANGE[1])) return false;
  const pairs = new Set<string>();
  for (const c of g.conns) {
    const fromOk = isSensor(c.from) || ids.has(c.from);
    const toOk = isMotor(c.to) || ids.has(c.to);
    if (!fromOk || !toOk || c.from === c.to) return false;
    if (!Number.isFinite(c.w) || c.w < 0 || c.w > W_MAX) return false;
    const key = `${c.from}>${c.to}`;
    if (pairs.has(key)) return false;
    pairs.add(key);
  }
  return true;
}
