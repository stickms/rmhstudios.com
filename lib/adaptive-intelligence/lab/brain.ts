/**
 * An Evolve agent's controller: its genome compiled into a small spiking network. Leaky integrate-and-fire neurons in
 * threshold units (tau 20 ms, threshold 1, reset 0, one 2 ms step refractory), one step of conduction delay, a bias
 * per neuron and Gaussian membrane noise. Sensors fire as Poisson processes at up to 150 Hz in proportion to what
 * they sense; each motor's speed is its firing rate, smoothed over 50 ms, against 40 Hz for full speed.
 *
 * Neuron order: sensors 0 to 5, motors 6 and 7, then the hidden neurons in genome order.
 */
import { FIRST_HIDDEN, N_IN } from './genome';
import type { Genome } from './genome';

export const BRAIN_DT = 2;
const TAU = 20;
const DECAY = Math.exp(-BRAIN_DT / TAU);
const SENSOR_P = (150 * BRAIN_DT) / 1000;
const MOTOR_TAU = 50;
const MOTOR_FULL_HZ = 40;
// Module-level copies of the imported constants, read in the hot loop.
const NI = N_IN;

export interface Brain {
  n: number;
  /** Genome id of each neuron, in brain order. */
  ids: Int32Array;
  bias: Float32Array;
  sign: Float32Array;
  rowStart: Uint32Array;
  tgt: Uint16Array;
  w: Float32Array;
  v: Float32Array;
  inbox: Float32Array;
  next: Float32Array;
  /** Which neurons spiked since the flags were last cleared. */
  fired: Uint8Array;
  motor: Float32Array;
}

export function compileBrain(g: Genome): Brain {
  const n = FIRST_HIDDEN + g.hidden.length;
  const ids = new Int32Array(n);
  const index = new Map<number, number>();
  for (let i = 0; i < FIRST_HIDDEN; i++) {
    ids[i] = i;
    index.set(i, i);
  }
  const bias = new Float32Array(n);
  const sign = new Float32Array(n).fill(1);
  bias[N_IN] = g.motorBias[0];
  bias[N_IN + 1] = g.motorBias[1];
  g.hidden.forEach((h, k) => {
    const i = FIRST_HIDDEN + k;
    ids[i] = h.id;
    index.set(h.id, i);
    bias[i] = h.bias;
    sign[i] = h.kind === 'inh' ? -1 : 1;
  });
  const rows: number[][] = Array.from({ length: n }, () => []);
  const ws: number[][] = Array.from({ length: n }, () => []);
  for (const c of g.conns) {
    const a = index.get(c.from);
    const b = index.get(c.to);
    if (a === undefined || b === undefined) continue;
    rows[a]!.push(b);
    ws[a]!.push(c.w);
  }
  const rowStart = new Uint32Array(n + 1);
  for (let i = 0; i < n; i++) rowStart[i + 1] = rowStart[i]! + rows[i]!.length;
  const tgt = new Uint16Array(rowStart[n]!);
  const w = new Float32Array(rowStart[n]!);
  for (let i = 0; i < n; i++) {
    tgt.set(rows[i]!, rowStart[i]!);
    w.set(ws[i]!, rowStart[i]!);
  }
  return {
    n,
    ids,
    bias,
    sign,
    rowStart,
    tgt,
    w,
    v: new Float32Array(n),
    inbox: new Float32Array(n),
    next: new Float32Array(n),
    fired: new Uint8Array(n),
    motor: new Float32Array(2),
  };
}

/**
 * One 2 ms step: sensors spike from `senses` (six intensities, 0 to 1), the rest integrate last step's spikes, and
 * the motors' smoothed rates update. `noise` is the membrane noise in threshold units per step; `gauss` a table of
 * standard normal draws.
 */
export function stepBrain(
  b: Brain,
  senses: Float32Array,
  noise: number,
  rand: () => number,
  gauss: Float32Array,
) {
  const { n, v, inbox, next, bias, sign, rowStart, tgt, w, fired } = b;
  const mask = gauss.length - 1;
  const kMotor = BRAIN_DT / MOTOR_TAU;
  for (let i = 0; i < n; i++) {
    let spike = false;
    if (i < NI) {
      inbox[i] = 0;
      spike = rand() < senses[i]! * SENSOR_P;
    }
    else {
      let x = v[i]! * DECAY + bias[i]! * (1 - DECAY) + inbox[i]!;
      inbox[i] = 0;
      if (noise > 0) x += noise * gauss[(rand() * gauss.length) & mask]!;
      if (x >= 1) {
        spike = true;
        v[i] = 0;
      } else v[i] = x < -2 ? -2 : x;
    }
    if (i >= NI && i < NI + 2) {
      const m = i - NI;
      b.motor[m]! += ((spike ? 1000 / BRAIN_DT : 0) - b.motor[m]!) * kMotor;
    }
    if (!spike) continue;
    fired[i] = 1;
    const s = sign[i]!;
    for (let q = rowStart[i]!; q < rowStart[i + 1]!; q++) next[tgt[q]!]! += s * w[q]!;
  }
  // swap: this step's arrivals become next step's inbox; the old inbox, now cleared, collects the step after
  b.inbox = next;
  b.next = inbox;
}

/** The two motors' drives as fractions of full speed: 0 up, not clamped, so a difference survives saturation. */
export function motorSpeeds(b: Brain): [number, number] {
  return [b.motor[0]! / MOTOR_FULL_HZ, b.motor[1]! / MOTOR_FULL_HZ];
}
