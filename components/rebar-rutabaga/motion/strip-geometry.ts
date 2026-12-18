/**
 * The nav strip's geometry, shared by the page (Chrome.tsx `Nav`) and the worker that boils it (strip.worker.ts): the
 * two torn edges, their sizes in the strip's user units (the SVG's viewBox is 0 -24 1200 104), and the messages.
 */
import { tornRectPath } from '@/lib/rebar-rutabaga/organic';

export const STRIP_W = 1200;
/** User units of margin round each path, inside its canvas. */
export const STRIP_MARGIN = 24;
/** The two edges: their path heights, and the paths at a given boil time, as the SVG draws them. */
export const STRIP_FRONT_H = 96;
export const STRIP_BACK_H = 112;
export const stripFront = (t: number) => tornRectPath({ seed: 401, w: STRIP_W, h: STRIP_FRONT_H, tear: 11, perSide: 56, t });
export const stripBack = (t: number) => tornRectPath({ seed: 402, w: STRIP_W, h: STRIP_BACK_H, tear: 16, perSide: 44, t });

export type ToStrip =
  | { type: 'init'; back: OffscreenCanvas; front: OffscreenCanvas; backFill: string; frontFill: string }
  | { type: 'size'; back: [number, number]; front: [number, number] }
  | { type: 'run' }
  | { type: 'stop' };
export type FromStrip = { type: 'drawn' };
