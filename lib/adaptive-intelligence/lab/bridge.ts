/**
 * From an evolved controller to a Compose network: one population of one leaky cell per neuron, so an agent's brain
 * can be opened, run and edited in the builder. The mapping is approximate by construction, and the two engines differ
 * (a 2 ms brain step with threshold 1 and reset 0, against a 0.5 ms leaky cell with a 20 mV gap from rest to threshold
 * and reset halfway), so the opened network is a likeness of the controller, not a replay of the agent.
 *
 * - A connection of weight w (threshold units) becomes a 20·w mV synapse, capped at the builder's limit, 2 ms delay.
 * - A neuron's bias b sets a background drive whose mean depolarisation is b·20 mV: 2000·b Hz of 0.5 mV events with
 *   the 20 ms membrane. A negative bias has no drive in the builder, so it opens as zero.
 * - The senses have no world to sense, so each fires on a steady drive the reader can change.
 */
import { FIRST_HIDDEN, MOTORS, N_IN, SENSORS } from './genome';
import type { Genome } from './genome';
import { DEFAULT_NOISE, DEFAULT_STDP, LIMITS } from './types';
import type { Composition, Population, Projection } from './types';

export type BrainNames = Record<(typeof SENSORS)[number] | (typeof MOTORS)[number], string> & {
  hidden: (n: number) => string;
  title: string;
};

/** The id of the population that stands for genome neuron `gid`. */
export function brainPopId(gid: number): string {
  if (gid < N_IN) return `s${gid}`;
  if (gid < FIRST_HIDDEN) return `m${gid - N_IN}`;
  return `h${gid}`;
}

export const SENSE_DRIVE_HZ = 20;

export function genomeToComposition(g: Genome, names: BrainNames, noise = 0.05): Composition {
  const cell = (id: string, name: string, kind: 'exc' | 'inh', x: number, y: number, bias: number): Population => ({
    id,
    name: name.slice(0, LIMITS.nameLength),
    kind,
    model: 'lif',
    izh: 'rs',
    size: 1,
    noise: Math.min(LIMITS.noise, (noise * 20) / Math.SQRT2),
    drive: Math.min(LIMITS.drive, Math.max(0, Math.round(2000 * bias))),
    driveWeight: 0.5,
    pulse: null,
    x,
    y,
  });
  const pops: Population[] = [];
  SENSORS.forEach((s, i) => {
    // two staggered columns, so each sense's label clears its neighbours'
    const p = cell(brainPopId(i), names[s], 'exc', i % 2 ? 0.17 : 0.05, 0.04 + (i * 0.92) / (N_IN - 1), 0);
    // a sense: every drive event fires the cell, at a steady rate
    p.drive = SENSE_DRIVE_HZ;
    p.driveWeight = 25;
    pops.push(p);
  });
  MOTORS.forEach((m, i) => pops.push(cell(brainPopId(N_IN + i), names[m], 'exc', 0.94, 0.3 + i * 0.4, g.motorBias[i]!)));
  // hidden cells in columns by module, at most six to a column
  const modules = [...new Set(g.hidden.map((h) => h.module))];
  const byModule = modules.map((m) => g.hidden.filter((h) => h.module === m));
  const columns: (typeof g.hidden)[] = [];
  for (const group of byModule) for (let k = 0; k < group.length; k += 5) columns.push(group.slice(k, k + 5));
  const room = Math.max(1, columns.length);
  columns.forEach((col, c) => {
    const x = columns.length === 1 ? 0.55 : 0.32 + (c * 0.48) / (room - 1);
    col.forEach((h, k) => {
      // alternate columns sit half a step lower, so labels in neighbouring columns do not meet
      const y = col.length === 1 ? 0.5 : 0.04 + (k * 0.84) / (col.length - 1) + (c % 2 ? 0.08 : 0);
      pops.push(cell(brainPopId(h.id), names.hidden(h.id - FIRST_HIDDEN + 1), h.kind, x, y, h.bias));
    });
  });
  const ids = new Set(pops.map((p) => p.id));
  const projections: Projection[] = [];
  for (const c of g.conns) {
    const from = brainPopId(c.from);
    const to = brainPopId(c.to);
    if (!ids.has(from) || !ids.has(to) || projections.length >= LIMITS.projections) continue;
    if (projections.some((q) => q.from === from && q.to === to)) continue;
    projections.push({
      id: `${from}-${to}`,
      from,
      to,
      p: 1,
      weight: Math.min(LIMITS.weight, Math.round(c.w * 20 * 10) / 10),
      delay: 2,
      plastic: false,
    });
  }
  const kept = pops.slice(0, LIMITS.populations);
  const keptIds = new Set(kept.map((p) => p.id));
  return {
    version: 1,
    name: names.title.slice(0, LIMITS.nameLength),
    seed: 1,
    populations: kept,
    projections: projections.filter((p) => keptIds.has(p.from) && keptIds.has(p.to)),
    noise: { ...DEFAULT_NOISE },
    stdp: { ...DEFAULT_STDP },
  };
}
