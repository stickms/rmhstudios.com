/**
 * What the page and the boil worker (boil.worker.ts) share: a boiling blob's shape, how it is painted, and the messages.
 * Shapes are drawn in a 100 by 100 user box, as the page's SVGs are (`viewBox="0 0 100 100"`), with a margin round it
 * for an outline that bites outward.
 */
import { blobPath } from '@/lib/rebar-rutabaga/organic';

export interface BoilShape {
  seed: number;
  r: number;
  rough: number;
  spikes: number;
  /** Boil speed: the shape at clock `s` is the blob at `t = s * speed`. */
  speed: number;
}

export interface BoilSpec {
  shape: BoilShape;
  /** User units of margin round the 100-unit box, inside the canvas. */
  margin: number;
  /** The colour inside the outline. */
  fill: string;
  /** A paper scan laid over the colour inside the outline, blended as the SVG blends it. */
  paper?: { url: string; op: 'screen' | 'multiply' | 'source-over' };
  /** An outline stroke in CSS pixels (the SVG's `vector-effect: non-scaling-stroke`). */
  stroke?: { color: string; px: number };
  /** Still shapes drawn over the blob, as later siblings in the SVG are. */
  extras?: { d: string; fill: string; alpha: number }[];
}

export const boilPath = (s: BoilShape, clock: number) =>
  blobPath({ seed: s.seed, cx: 50, cy: 50, r: s.r, roughness: s.rough, spikes: s.spikes, t: clock * s.speed });

/** The farthest a blob's outline reaches past its 100-unit box, plus a stroke's width, in user units. */
export function boilMargin(s: BoilShape, stroke = 0): number {
  return Math.max(6, Math.ceil(s.r * (1 + s.rough * 1.6 + s.spikes) - 50 + stroke + 1));
}

export type ToBoil =
  | { type: 'add'; id: number; canvas: OffscreenCanvas; spec: BoilSpec }
  | { type: 'remove'; id: number }
  /** The canvas bitmap's size, and bitmap pixels per CSS pixel (for stroke widths). */
  | { type: 'size'; id: number; w: number; h: number; scale: number }
  | { type: 'show'; id: number; on: boolean }
  /** New colours, when a state such as focus recolours the SVG. */
  | { type: 'paint'; id: number; fill: string; stroke?: string }
  | { type: 'run' }
  | { type: 'stop' };

export type FromBoil = { type: 'drawn'; id: number };
