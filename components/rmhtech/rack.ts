/**
 * The traces on the models rack: one real run of each model, drawn on a 10 by 4 graticule. Every trace comes from the
 * model's own integrator (`lib/adaptive-intelligence/neuro.ts`, `neuro-sheet.ts`); the multi-compartment and rate
 * models use the two small functions added for the datasheets. Each channel states its own scale (units per division)
 * because a scope does.
 */
import { IZHIKEVICH_KINDS, hhRun, izhikevichTrace, lifTrace } from '@/lib/adaptive-intelligence/neuro';
import { rateTrace, twoCompartmentRun } from '@/lib/adaptive-intelligence/neuro-sheet';
import type { ModelId } from '@/lib/adaptive-intelligence/models';

export const SCOPE_W = 400;
export const SCOPE_H = 160;
/** Graticule: ten columns by four rows, 40 units each. */
export const DIV = 40;

export interface Channel {
  id: ModelId;
  /** FLOP per step per cell, the order of magnitude from each datasheet's cost rows; used only to sort. */
  flop: number;
  /** State variables per cell on the rack's scale: 0 is a population, 5 is a tree of compartments. */
  detail: 0 | 1 | 2 | 4 | 5;
  /** The state, as symbols. */
  vars: string;
  /** Unit and range of the vertical axis, and the time window in ms. */
  unit: string;
  lo: number;
  hi: number;
  window: number;
  /** Traces to draw, strongest first. */
  lines: { x: number[]; y: number[]; role: 'main' | 'aux' }[];
  /** Spike times, drawn as ticks at the top of the screen. */
  spikes: number[];
}

const f = (n: number) => Math.round(n * 10) / 10;

/** An SVG path for a series, mapped onto the graticule. */
export function scopePath(x: number[], y: number[], lo: number, hi: number, window: number): string {
  const pts: string[] = [];
  for (let i = 0; i < x.length; i++) {
    if (x[i]! > window) break;
    const px = (x[i]! / window) * SCOPE_W;
    const py = SCOPE_H - ((Math.min(hi, Math.max(lo, y[i]!)) - lo) / (hi - lo)) * SCOPE_H;
    pts.push(`${f(px)} ${f(py)}`);
  }
  return `M${pts.join('L')}`;
}

export function buildChannels(): Channel[] {
  const lif = lifTrace(0.8, 100, 0.1);
  const izh = izhikevichTrace(IZHIKEVICH_KINDS[0]!, 10, 100);
  const hh = hhRun('rk4', 0.025, 10, 40);
  const mc = twoCompartmentRun(700, 100);
  const rate = rateTrace(10, 0, 100);
  return [
    {
      id: 'lif',
      flop: 10,
      detail: 1,
      vars: 'V',
      unit: 'mV',
      lo: -74,
      hi: -46,
      window: 100,
      lines: [{ x: lif.t, y: lif.v, role: 'main' }],
      spikes: lif.spikes,
    },
    {
      id: 'izhikevich',
      flop: 13,
      detail: 2,
      vars: 'v, u',
      unit: 'mV',
      lo: -80,
      hi: 40,
      window: 100,
      lines: [{ x: izh.t, y: izh.v, role: 'main' }],
      spikes: izh.t.filter((_, i) => izh.v[i] === 30),
    },
    {
      id: 'hodgkin-huxley',
      flop: 100,
      detail: 4,
      vars: 'V, m, h, n',
      unit: 'mV',
      lo: -80,
      hi: 40,
      window: 40,
      lines: [{ x: hh.t, y: hh.v, role: 'main' }],
      spikes: [],
    },
    {
      id: 'multicompartment',
      flop: 500,
      detail: 5,
      vars: 'V per compartment',
      unit: 'mV',
      lo: -74,
      hi: -44,
      window: 100,
      lines: [
        { x: mc.t, y: mc.dendrite, role: 'aux' },
        { x: mc.t, y: mc.soma, role: 'main' },
      ],
      spikes: mc.spikes,
    },
    {
      id: 'rate',
      flop: 1,
      detail: 0,
      vars: 'r',
      unit: 'Hz',
      lo: 0,
      hi: 100,
      window: 100,
      lines: [{ x: rate.t, y: rate.r, role: 'main' }],
      spikes: [],
    },
  ];
}
