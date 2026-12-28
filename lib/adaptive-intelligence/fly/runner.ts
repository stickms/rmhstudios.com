/**
 * What the worker does with the brain between frames, kept free of worker globals so it can be tested: run steps,
 * count the readout neurons' spikes and smooth them into rates, count spikes per class, keep the raster rows (the
 * readout neurons, then the most recently active of the rest) and collect a frame's spiking neurons for the map.
 */
import type { FlyGraph } from './graph';
import { FlyBrain } from './lif';
import type { DriveName, FlyMeta, FrameMsg, ReadoutKey } from './protocol';
import { RASTER_ROWS, READOUTS } from './protocol';

/** Smoothing of the readout rates, ms of brain time. */
export const RATE_TAU_MS = 100;
const MAX_DOTS = 3000;
const MAX_RASTER = 20000;

export function readoutNeurons(meta: FlyMeta): number[][] {
  const n = meta.named;
  const side = (s: { left: number[]; right: number[] }, k: ReadoutKey) => (k.endsWith('L') ? s.left : s.right);
  return READOUTS.map((k) => {
    const base = k.slice(0, -1) as keyof typeof n;
    const set = n[base];
    return 'left' in set ? side(set, k) : [];
  });
}

export function driveNeurons(meta: FlyMeta, name: DriveName): number[] {
  const n = meta.named;
  switch (name) {
    case 'sugar':
      return n.sugar.idx;
    case 'jon':
      return n.jon.idx;
    case 'loom':
      return [...n.lc4.left, ...n.lc4.right, ...n.lplc2.left, ...n.lplc2.right];
    case 'p9L':
      return n.p9.left;
    case 'p9R':
      return n.p9.right;
  }
}

export class BrainRunner {
  readonly brain: FlyBrain;
  readonly meta: FlyMeta;
  readonly readouts: number[][];
  readonly fixedRows: Int32Array;
  readonly classSize: Uint32Array;
  private readonly readoutOf: Int16Array;
  private readonly rowOf: Int16Array;
  private readonly rows: Int32Array;
  private readonly rowLast: Float64Array;
  private rowsDirty = true;
  private readonly rates: Float32Array;
  private readonly counts: Uint16Array;
  private readonly classCounts: Uint32Array;
  private raster: Uint32Array = new Uint32Array(4096);
  private rasterN = 0;
  private dots: Uint32Array = new Uint32Array(MAX_DOTS);
  private dotsN = 0;
  private seen = 0;
  private frameSpikes = 0;
  private frameStart = 0;
  private frameSteps = 0;

  constructor(core: WebAssembly.Module, graph: FlyGraph, meta: FlyMeta, seed: number) {
    this.brain = new FlyBrain(core, graph, {}, seed);
    this.meta = meta;
    this.readouts = readoutNeurons(meta);
    this.readoutOf = new Int16Array(graph.n).fill(-1);
    this.readouts.forEach((ids, r) => ids.forEach((i) => (this.readoutOf[i] = r)));
    const fixed = this.readouts.flat();
    this.fixedRows = Int32Array.from(fixed);
    this.rows = new Int32Array(RASTER_ROWS).fill(-1);
    this.rowLast = new Float64Array(RASTER_ROWS).fill(-Infinity);
    this.rowOf = new Int16Array(graph.n).fill(-1);
    fixed.forEach((i, r) => {
      this.rows[r] = i;
      this.rowOf[i] = r;
      this.rowLast[r] = Infinity; // never replaced
    });
    this.rates = new Float32Array(READOUTS.length);
    this.counts = new Uint16Array(READOUTS.length);
    this.classSize = new Uint32Array(meta.classes.length);
    for (let i = 0; i < graph.n; i++) this.classSize[graph.cls[i]!]!++;
    this.classCounts = new Uint32Array(meta.classes.length);
  }

  get timeMs(): number {
    return this.brain.step * this.brain.p.dt;
  }

  setDrive(name: DriveName, rate: number): void {
    this.brain.setDrive(name, driveNeurons(this.meta, name), rate);
  }

  reset(): void {
    this.brain.reset();
    this.rates.fill(0);
    this.beginFrame();
  }

  beginFrame(): void {
    this.counts.fill(0);
    this.classCounts.fill(0);
    this.rasterN = 0;
    this.dotsN = 0;
    this.seen = 0;
    this.frameSpikes = 0;
    this.frameStart = this.timeMs;
    this.frameSteps = 0;
  }

  /** Run `steps` steps of dt, accumulating into the current frame. */
  run(steps: number): void {
    const b = this.brain;
    const cls = b.graph.cls;
    const decay = Math.exp(-b.p.dt / RATE_TAU_MS);
    const perSpike = 1000 / RATE_TAU_MS; // one spike adds 1/tau to a rate in Hz
    const rates = this.rates;
    for (let s = 0; s < steps; s++) {
      b.advance();
      for (let r = 0; r < rates.length; r++) rates[r]! *= decay;
      const ns = b.spikeCount;
      this.frameSpikes += ns;
      const stepInFrame = this.frameSteps++;
      for (let q = 0; q < ns; q++) {
        const i = b.spikes[q]!;
        this.classCounts[cls[i]!]!++;
        const r = this.readoutOf[i]!;
        if (r >= 0) {
          this.counts[r]!++;
          rates[r]! += perSpike / this.readouts[r]!.length;
        }
        let row = this.rowOf[i]!;
        if (row < 0) row = this.claimRow(i);
        else if (this.rowLast[row] !== Infinity) this.rowLast[row] = b.step;
        if (row >= 0 && this.rasterN < MAX_RASTER) {
          if (this.rasterN === this.raster.length) {
            const g = new Uint32Array(this.raster.length * 2);
            g.set(this.raster);
            this.raster = g;
          }
          this.raster[this.rasterN++] = ((row << 24) | (stepInFrame & 0xffffff)) >>> 0;
        }
        // reservoir sample of the frame's spiking neurons
        this.seen++;
        if (this.dotsN < MAX_DOTS) this.dots[this.dotsN++] = i;
        else {
          const j = Math.floor(((this.seen * 2654435761) >>> 0) % this.seen);
          if (j < MAX_DOTS) this.dots[j] = i;
        }
      }
    }
  }

  /** Give neuron i the raster row whose neuron fired longest ago. */
  private claimRow(i: number): number {
    let best = -1;
    let oldest = Infinity;
    for (let r = this.fixedRows.length; r < RASTER_ROWS; r++) {
      const last = this.rowLast[r]!;
      if (last < oldest) {
        oldest = last;
        best = r;
      }
    }
    if (best < 0) return -1;
    const prev = this.rows[best]!;
    if (prev >= 0) this.rowOf[prev] = -1;
    this.rows[best] = i;
    this.rowOf[i] = best;
    this.rowLast[best] = this.brain.step;
    this.rowsDirty = true;
    return best;
  }

  endFrame(extra: { rtf: number; capacity: number; running: boolean }): FrameMsg {
    const ms = this.frameSteps * this.brain.p.dt;
    const classHz = new Float32Array(this.classCounts.length);
    if (ms > 0) {
      for (let c = 0; c < classHz.length; c++) {
        const size = this.classSize[c]!;
        classHz[c] = size ? (this.classCounts[c]! / size) * (1000 / ms) : 0;
      }
    }
    const msg: FrameMsg = {
      type: 'frame',
      t: this.timeMs,
      t0: this.frameStart,
      rtf: extra.rtf,
      capacity: extra.capacity,
      running: extra.running,
      rates: this.rates.slice(),
      counts: this.counts.slice(),
      classHz,
      spikes: this.frameSpikes,
      active: this.brain.activeNeurons,
      raster: this.raster.slice(0, this.rasterN),
      rows: this.rowsDirty ? this.rows.slice() : null,
      dots: this.dots.slice(0, this.dotsN),
    };
    this.rowsDirty = false;
    this.beginFrame();
    return msg;
  }
}
