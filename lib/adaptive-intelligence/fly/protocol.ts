/**
 * Messages between the page and the brain worker (fly.worker.ts), and the fixed list of readout neurons.
 * The page sends commands; the worker answers with load progress, one `ready`, and `frame`s at about 15 per second.
 */

/** The descending and motor neurons the controller reads, in a fixed order (indices into `FrameMsg.rates`). */
export const READOUTS = [
  'mn9L',
  'mn9R',
  'adn1L',
  'adn1R',
  'abn1L',
  'abn1R',
  'adn2L',
  'adn2R',
  'p9L',
  'p9R',
  'dna01L',
  'dna01R',
  'dna02L',
  'dna02R',
  'mdnL',
  'mdnR',
  'gfL',
  'gfR',
] as const;
export type ReadoutKey = (typeof READOUTS)[number];
export const R = Object.fromEntries(READOUTS.map((k, i) => [k, i])) as Record<ReadoutKey, number>;

/** Named Poisson inputs the page can set. */
export type DriveName = 'sugar' | 'jon' | 'loom' | 'p9L' | 'p9R';

/** Raster rows: the readout neurons first, then the most recently active of everything else. */
export const RASTER_ROWS = 192;

export interface NamedSide {
  type: string;
  left: number[];
  right: number[];
  source: string;
}
export interface NamedSet {
  idx: number[];
  missing: number;
  source: string;
}
export interface FlyMeta {
  version: number;
  file: string;
  bytes: number;
  rawBytes: number;
  neurons: number;
  edges: number;
  synapses: number;
  allPairs: number;
  allSynapses: number;
  minSyn: number;
  inhibitory: number;
  classes: string[];
  neuropils: string[];
  named: {
    sugar: NamedSet;
    jon: NamedSet;
    mn9: NamedSide;
    adn1: NamedSide;
    adn2: NamedSide;
    abn1: NamedSide;
    p9: NamedSide;
    dna01: NamedSide;
    dna02: NamedSide;
    mdn: NamedSide;
    gf: NamedSide;
    lc4: NamedSide;
    lplc2: NamedSide;
  };
  sources: Record<string, string>;
}

export type ToWorker =
  | { type: 'load'; url: string; metaUrl: string; seed: number }
  | { type: 'run'; speed: number }
  | { type: 'pause' }
  | { type: 'step'; ms: number }
  | { type: 'drive'; name: DriveName; rate: number }
  | { type: 'noise'; hz: number }
  | { type: 'reset' };

export interface ReadyMsg {
  type: 'ready';
  meta: FlyMeta;
  /** class index per neuron */
  cls: Uint8Array;
  /** x, y per neuron, 0..255 */
  pos: Uint8Array;
  /** neurons per class */
  classSize: Uint32Array;
  /** neuron index of each fixed raster row */
  fixedRows: Int32Array;
  decodeMs: number;
}

export interface FrameMsg {
  type: 'frame';
  /** brain time at the end of the frame, ms */
  t: number;
  /** brain time at the start of the frame, ms */
  t0: number;
  /** brain ms per wall ms over the last second, as run */
  rtf: number;
  /** brain ms per wall ms of computing alone: what the device could do flat out */
  capacity: number;
  running: boolean;
  /** firing rate per readout, Hz, smoothed over 100 ms of brain time */
  rates: Float32Array;
  /** spikes per readout in this frame */
  counts: Uint16Array;
  /** spikes per neuron per second in each class over this frame */
  classHz: Float32Array;
  /** spikes in this frame, all neurons */
  spikes: number;
  /** neurons being integrated (not at rest) */
  active: number;
  /** raster spikes: (row << 24) | step within the frame */
  raster: Uint32Array;
  /** neuron index of each raster row; only sent when it changed */
  rows: Int32Array | null;
  /** neurons that spiked in this frame (at most a few thousand, sampled evenly) */
  dots: Uint32Array;
}

export interface ProgressMsg {
  type: 'progress';
  loaded: number;
  total: number;
  phase: 'download' | 'decode';
}

export interface ErrorMsg {
  type: 'error';
  message: string;
}

export type FromWorker = ReadyMsg | FrameMsg | ProgressMsg | ErrorMsg;
