/**
 * The whole-brain leaky integrate-and-fire network (params.ts), stepped on the CSR graph (graph.ts).
 *
 * One step of dt follows Brian 2's schedule, which the published model runs on:
 *   1. state update  every non-refractory neuron integrates v and g exactly over dt
 *   2. threshold     a non-refractory neuron with v above threshold spikes
 *   3. synapses      spikes from `delay` ago add w to their targets' g (a ring of spike lists, one slot per step);
 *                    Poisson inputs add W_syn x 250 to v of the stimulated neurons
 *   4. reset         a neuron that spiked goes to V_reset with g = 0 and starts its refractory period
 *
 * Event-driven: only neurons that are not at rest are integrated. A neuron joins them when input reaches it and leaves
 * when |v - V_rest| and |g| have both decayed below 0.001 mV (set to exactly rest), which is the one approximation over
 * the published model; at 7 mV from threshold it changes no spike. When many neurons are awake the step sweeps them all
 * with SIMD instead, which gives the same result for less.
 *
 * The step itself is Rust compiled to WebAssembly (core/, built by `pnpm fly:wasm`); this file owns the constants, the
 * layout of the graph in the core's memory, and the names of the inputs. Each brain is its own instance.
 *
 * Deterministic: the only randomness (Poisson input, spontaneous spikes) comes from one `mulberry32` stream.
 */
import { FLY_ABI_VERSION, type FlyCoreExports } from './core-abi';
import type { FlyGraph } from './graph';
import { SHIU_PARAMS } from './params';
import type { LifParams } from './params';

/** An edge in the core is one word: the target in the low bits, the synapse count above it. */
const TARGET_BITS = 18;

export class FlyBrain {
  readonly n: number;
  readonly graph: FlyGraph;
  readonly p: LifParams;
  /** how many neurons spiked in the last step; `spikes[0 .. spikeCount)` lists them */
  spikeCount = 0;
  /** steps taken */
  step = 0;

  private readonly core: FlyCoreExports;
  private readonly driveSlots = new Map<string, number>();
  private noise = 0;
  private spikeView = new Uint32Array(0);

  constructor(module: WebAssembly.Module, graph: FlyGraph, params: Partial<LifParams> = {}, seed = 1) {
    const core = new WebAssembly.Instance(module, {}).exports as unknown as FlyCoreExports;
    const version = core.fly_abi_version();
    if (version !== FLY_ABI_VERSION) throw new Error(`fly core ABI ${version} does not match ${FLY_ABI_VERSION}`);
    this.core = core;
    this.graph = graph;
    this.n = graph.n;
    this.p = { ...SHIU_PARAMS, ...params };
    const p = this.p;
    const { n } = graph;
    const edges = graph.targets.length;
    if (n > 1 << TARGET_BITS) throw new Error(`a brain of ${n} neurons does not fit the core`);
    // exact solution of du/dt = (g - u)/tauM, dg/dt = -g/tauSyn over one step
    const decayG = Math.exp(-p.dt / p.tauSyn);
    const decayU = Math.exp(-p.dt / p.tauM);
    const gToU =
      p.tauSyn === p.tauM ? (p.dt / p.tauM) * decayU : (p.tauSyn / (p.tauSyn - p.tauM)) * (decayG - decayU);
    core.fly_new(
      n,
      edges,
      Math.max(1, Math.round(p.delay / p.dt)),
      Math.round(p.refractory / p.dt),
      decayG,
      decayU,
      gToU,
      p.vThreshold - p.vRest,
      p.wSyn * p.poissonScale,
      p.dt / 1000,
      seed,
    );
    new Uint32Array(core.memory.buffer, core.fly_offsets(), n + 1).set(graph.offsets);
    const packed = new Uint32Array(core.memory.buffer, core.fly_edges(), edges);
    for (let k = 0; k < edges; k++) {
      // The largest count in the connectome is far below the 14 bits left over; a larger one would wrap, so it is capped.
      packed[k] = graph.targets[k]! | (Math.min(graph.counts[k]!, 0x3fff) << TARGET_BITS);
    }
    const weights = new Float32Array(core.memory.buffer, core.fly_weights(), n);
    for (let i = 0; i < n; i++) weights[i] = graph.inhibitory[i] ? -p.wSyn : p.wSyn;
  }

  // The core's memory can grow, which detaches every view of it, so each is made from the current buffer.
  get spikes(): Uint32Array {
    const { buffer } = this.core.memory;
    if (this.spikeView.buffer !== buffer) this.spikeView = new Uint32Array(buffer, this.core.fly_spikes(), this.n);
    return this.spikeView;
  }

  /** v - V_rest, mV. A view of the core's memory: read it again after a step. */
  get u(): Float32Array {
    return new Float32Array(this.core.memory.buffer, this.core.fly_u(), this.n);
  }

  /** synaptic conductance term, mV; a view like `u` */
  get g(): Float32Array {
    return new Float32Array(this.core.memory.buffer, this.core.fly_g(), this.n);
  }

  /** spontaneous spikes per neuron per second (0 in the published model) */
  get noiseHz(): number {
    return this.noise;
  }
  set noiseHz(hz: number) {
    this.noise = hz;
    this.core.fly_noise(hz);
  }

  /** Set (or with rate 0, clear) a named Poisson input. Its neurons lose their refractory period, as in model.py. */
  setDrive(name: string, idx: ArrayLike<number>, rate: number): void {
    let slot = this.driveSlots.get(name);
    if (slot === undefined) this.driveSlots.set(name, (slot = this.driveSlots.size));
    const at = this.core.fly_drive_alloc(slot, idx.length);
    if (idx.length) new Uint32Array(this.core.memory.buffer, at, idx.length).set(idx);
    this.core.fly_drive_set(slot, Math.max(0, rate));
  }

  /** Neurons currently integrated (not at rest). */
  get activeNeurons(): number {
    return this.core.fly_active();
  }

  /** Integrate a neuron whose `u` or `g` was written from outside. */
  wake(neuron: number): void {
    this.core.fly_wake(neuron);
  }

  /** Back to rest: no spikes in flight, every neuron at V_rest. Drives are kept. */
  reset(): void {
    this.core.fly_reset();
    this.spikeCount = 0;
    this.step = 0;
  }

  /** Advance one dt. */
  advance(): void {
    this.spikeCount = this.core.fly_advance();
    this.step++;
  }
}
