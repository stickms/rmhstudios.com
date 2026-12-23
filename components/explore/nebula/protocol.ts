/**
 * What the nebula's page side (./host.ts) and its engine (./engine.ts) say to each other. The engine runs in a worker
 * (./render.worker.ts) that owns the canvas, so these are messages; where a browser cannot hand a canvas to a worker the
 * engine runs on the page and the same messages are plain calls. Times never cross: each side reads its own clock.
 */
import type { ExploreIndexModel, HubId } from '@/lib/explore-index';
import type { FogSeat } from './fog';

/** Where the canvas and the stage are, measured on the page (CSS px). */
export interface NebulaLayout {
  /** The canvas's size. */
  w: number;
  h: number;
  dpr: number;
  /** The stage inside the canvas: its offset and size. */
  sx: number;
  sy: number;
  sw: number;
  sh: number;
  /** The canvas's left edge in the window, its top and the stage's top in the document, the stage's height. */
  canvasLeft: number;
  canvasTop: number;
  hostTop: number;
  hostH: number;
  scrollY: number;
}

/** What the page knows that decides whether the stage may move. */
export interface NebulaEnv {
  /** The stage is on screen. */
  seen: boolean;
  hidden: boolean;
  focused: boolean;
  /** Globe motion Still, OS reduced motion or a low-end device: one still picture. */
  still: boolean;
  /** The site's fixed tempo (lib/tempo.ts). */
  tempo: number;
}

/** A painted sky (./fog.ts): an `ImageBitmap` from the painter's worker, or a canvas painted on the page. */
export type FogImage = ImageBitmap | HTMLCanvasElement | OffscreenCanvas;

export type NebulaIn =
  /** `links`: per body, in the engine's order (each planet, then every planet's moons), 0 when it has no link, 1 for
   *  a link that is only a target, 2 for one with something drawn on it (a picture) that must track its body closely. */
  | { type: 'init'; canvas?: OffscreenCanvas; model: ExploreIndexModel; links: number[]; env: NebulaEnv }
  | { type: 'layout'; layout: NebulaLayout }
  | { type: 'scroll'; scrollY: number }
  | { type: 'pointer'; known: boolean; x: number; y: number }
  | { type: 'lit'; hubs: HubId[] }
  | { type: 'env'; env: NebulaEnv }
  | { type: 'fog'; key: string; image: FogImage | null }
  /** The opening: `open` draws its first moment and holds it; `go` starts its clock, once the page has been painted. */
  | { type: 'open' }
  | { type: 'go' }
  | { type: 'collapse' }
  | { type: 'destroy' };

/** The closing's length at tempo 1, and when in it (0 to 1) the horizon starts to flood the sky: the page raises its own
 *  layer of the same colour then (./host.ts), so the two arrive together. */
export const COLLAPSE_MS = 600;
export const FLOOD_AT = 0.5;

export type NebulaPhase = 'burst' | 'blast' | 'collapse' | null;

export type NebulaOut =
  /** The worker's code has loaded (./render.worker.ts): the page may hand it the canvas. */
  | { type: 'ready' }
  /** The links that moved since the last frame: `[index, dx, dy]` triples. The wrapper's offset when it moved. */
  | { type: 'frame'; links: Float32Array | null; drift: [number, number] | null }
  | { type: 'phase'; phase: NebulaPhase }
  | { type: 'live'; on: boolean }
  | { type: 'drawn' }
  | { type: 'collapsed' }
  /** The engine wants the sky painted for this size: the page paints it (./fog.worker.ts) and answers `fog`. */
  | { type: 'fog'; key: string; w: number; h: number; seats: FogSeat[] };

export type NebulaEmit = (message: NebulaOut, transfer?: Transferable[]) => void;
