/**
 * What the page and the boil worker (boil.worker.ts) share: a boiling shape, how it is painted, and the messages.
 * Shapes are drawn in the user box of the SVG they replace (`view`, 100 by 100 unless given), with a margin round it
 * for an outline that bites outward.
 */
import { blobPath, wobbleLine } from '@/lib/rebar-rutabaga/organic';

export interface BoilShape {
  kind?: 'blob';
  seed: number;
  r: number;
  rough: number;
  spikes: number;
  /** Boil speed: the shape at clock `s` is the blob at `t = s * speed`. */
  speed: number;
}

/** A wobbling line, whose amplitude the page can raise (`bend`, from the scroll). */
export interface LineShape {
  kind: 'line';
  seed: number;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  amp: number;
  step: number;
  speed: number;
}

export interface BoilSpec {
  shape: BoilShape | LineShape;
  /** The user box, as the SVG's viewBox width and height (default 100 by 100). */
  view?: [number, number];
  /** User units of margin round the user box, inside the canvas. */
  margin: number;
  /** The colour inside the outline, or 'none'. */
  fill: string;
  /** Redraws a second on its own schedule; without it the item takes turns with the page's other blobs. */
  fps?: number;
  /** A paper scan laid over the colour inside the outline, blended as the SVG blends it. */
  paper?: { url: string; op: 'screen' | 'multiply' | 'source-over' };
  /** An outline stroke in CSS pixels (the SVG's `vector-effect: non-scaling-stroke`). */
  stroke?: { color: string; px: number; cap?: CanvasLineCap };
  /** Still shapes drawn over the blob, as later siblings in the SVG are. */
  extras?: { d: string; fill: string; alpha: number }[];
}

export const boilPath = (s: BoilShape | LineShape, clock: number, bend = 0) =>
  s.kind === 'line'
    ? wobbleLine({ seed: s.seed, x1: s.x1, y1: s.y1, x2: s.x2, y2: s.y2, amp: s.amp + bend, step: s.step, t: clock * s.speed })
    : blobPath({ seed: s.seed, cx: 50, cy: 50, r: s.r, roughness: s.rough, spikes: s.spikes, t: clock * s.speed });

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
  /** The page's live parameter for a shape (a line's bend); the worker redraws at once. */
  | { type: 'param'; id: number; bend: number }
  /** New colours, when a state such as focus recolours the SVG. */
  | { type: 'paint'; id: number; fill: string; stroke?: string }
  | { type: 'run' }
  | { type: 'stop' };

export type FromBoil = { type: 'drawn'; id: number };
