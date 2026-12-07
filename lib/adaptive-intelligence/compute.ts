/**
 * The compute-budget estimate behind the scale ladder and the calculator.
 *
 * A point-neuron network simulated in a clock-driven way costs two things per
 * biological second: advancing every neuron's state every step, and delivering
 * every synaptic event. The estimate below is a first-order count with the
 * constants stated, so a reader can change them; it is not a benchmark.
 *
 *   updates/s   = N * (1000 / dt)
 *   events/s    = N * K * r
 *   FLOP/s      = updates/s * f_n + events/s * f_s
 *   memory      = N * K * b_s + N * b_n
 *   spikes/s    = N * r
 *   comm bytes/s = spikes/s * b_m * min(ranks, K)
 *
 * (N neurons, K synapses per neuron, r mean rate in Hz, dt in ms, per second of
 * biological time simulated in real time.)
 */
export interface ComputeInput {
  neurons: number;
  synapsesPerNeuron: number;
  rateHz: number;
  dtMs: number;
  /** FLOP to advance one neuron by one step. */
  flopPerUpdate: number;
  /** FLOP to deliver one synaptic event. */
  flopPerEvent: number;
  /** Bytes per synapse (target index and weight). */
  bytesPerSynapse: number;
  /** Bytes of state per neuron. */
  bytesPerNeuron: number;
  /** Bytes in one spike message. */
  bytesPerSpike: number;
  /** Compute ranks the network is spread across. */
  ranks: number;
}

export const COMPUTE_DEFAULTS: Omit<ComputeInput, 'neurons' | 'synapsesPerNeuron' | 'rateHz'> = {
  dtMs: 0.1,
  flopPerUpdate: 10,
  flopPerEvent: 10,
  bytesPerSynapse: 8,
  bytesPerNeuron: 64,
  bytesPerSpike: 8,
  ranks: 1,
};

export interface ComputeEstimate {
  synapses: number;
  memoryBytes: number;
  updatesPerSecond: number;
  eventsPerSecond: number;
  flopPerSecond: number;
  spikesPerSecond: number;
  commBytesPerSecond: number;
}

export function estimateCompute(i: ComputeInput): ComputeEstimate {
  const synapses = i.neurons * i.synapsesPerNeuron;
  const updatesPerSecond = i.neurons * (1000 / i.dtMs);
  const eventsPerSecond = synapses * i.rateHz;
  const spikesPerSecond = i.neurons * i.rateHz;
  return {
    synapses,
    memoryBytes: synapses * i.bytesPerSynapse + i.neurons * i.bytesPerNeuron,
    updatesPerSecond,
    eventsPerSecond,
    flopPerSecond: updatesPerSecond * i.flopPerUpdate + eventsPerSecond * i.flopPerEvent,
    spikesPerSecond,
    commBytesPerSecond: spikesPerSecond * i.bytesPerSpike * Math.max(0, Math.min(i.ranks, i.synapsesPerNeuron)),
  };
}

const SI = ['', 'k', 'M', 'G', 'T', 'P', 'E', 'Z'];

/** 1.2e15 -> "1.2 P" with the given unit appended ("FLOP/s", "B"). */
export function formatSi(value: number, unit: string): string {
  if (!Number.isFinite(value) || value <= 0) return `0 ${unit}`;
  const idx = Math.max(0, Math.min(SI.length - 1, Math.floor(Math.log10(value) / 3)));
  const scaled = value / 10 ** (idx * 3);
  const digits = scaled >= 100 ? 0 : scaled >= 10 ? 1 : 2;
  return `${scaled.toFixed(digits)} ${SI[idx]}${unit}`;
}

/** One rung of the scale ladder. `k` and `rate` are the stated assumptions; neuron counts are from the cited sources. */
export interface Rung {
  id: 'neuron' | 'brunel' | 'microcircuit' | 'worm' | 'fly' | 'mouse' | 'human';
  neurons: number;
  synapsesPerNeuron: number;
  rateHz: number;
  /** Whether the neuron count is an order-of-magnitude figure rather than a published count. */
  approximate: boolean;
  /** Whether synapses per neuron comes from the cited model or is the page's stated assumption. */
  kSource: 'model' | 'assumed';
}

export const RUNGS: readonly Rung[] = [
  { id: 'neuron', neurons: 1, synapsesPerNeuron: 0, rateHz: 10, approximate: false, kSource: 'model' },
  { id: 'brunel', neurons: 12_500, synapsesPerNeuron: 1_250, rateHz: 5, approximate: false, kSource: 'model' },
  { id: 'microcircuit', neurons: 77_169, synapsesPerNeuron: 3_900, rateHz: 3, approximate: false, kSource: 'model' },
  { id: 'worm', neurons: 302, synapsesPerNeuron: 20, rateHz: 5, approximate: false, kSource: 'assumed' },
  { id: 'fly', neurons: 139_255, synapsesPerNeuron: 360, rateHz: 5, approximate: false, kSource: 'model' },
  { id: 'mouse', neurons: 7e7, synapsesPerNeuron: 1_000, rateHz: 5, approximate: true, kSource: 'assumed' },
  { id: 'human', neurons: 8.6e10, synapsesPerNeuron: 1_000, rateHz: 1, approximate: false, kSource: 'assumed' },
];

export function rungEstimate(r: Rung, dtMs = 0.1): ComputeEstimate {
  return estimateCompute({
    ...COMPUTE_DEFAULTS,
    dtMs,
    neurons: r.neurons,
    synapsesPerNeuron: r.synapsesPerNeuron,
    rateHz: r.rateHz,
    ranks: 1,
  });
}
