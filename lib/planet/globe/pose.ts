/**
 * What the light is told: every number of a picture in one flat list (light.ts draws it). A picture goes over into another
 * number by number, on the curve the stylesheet moves the ball on.
 */
import { HAND, LIMBS } from './shaders';
import { MOST } from './tree';

/** Of a limb: its end `x y`, `fork`, `lean` (tree.ts), how much has grown, how hot it is, how much it is there. */
export const PER = 7;
export const BALL = LIMBS * PER;
/** Of the ball: its half width and half height on screen, px; its core; how light behaves in it. */
export const PARTS = ['rx', 'ry', 'x', 'y', 'core', 'fat', 'weave', 'twigs', 'halo', 'disc', 'up', 'pull'] as const;
export const NAMES = BALL + PARTS.length;
/** Of a name: its middle, half its width, half its height. */
export const SIZE = NAMES + MOST * 4;
export type Pose = Float32Array<ArrayBuffer>;

/** Colours, three numbers each: the glass's six, then one for each limb. */
export const INKS = ['deep', 'edge', 'light', 'hot', 'dye-a', 'dye-b'] as const;
export const COLOURS = (INKS.length + LIMBS) * 3;

export type Pane = 'rest' | 'wide';
/** What of the ball a canvas shows: from here to there, in the ball's half width and half height. */
export type Part = [x0: number, y0: number, x1: number, y1: number];
export type Told =
  /** `size` only for a new canvas and for a window that is quite another: what is on it goes out with its old size. */
  | { to: 'pane'; name: Pane; canvas?: OffscreenCanvas; part: Part; size?: [number, number] }
  /** Which canvas is the one that is looked at. The other goes on until it is told to clear. */
  | { to: 'on'; name: Pane }
  | { to: 'clear'; name: Pane }
  /** `guess` is the start it was given before the real one was known. */
  | { to: 'go'; pose: Pose; at: number; last: number; guess?: number }
  | { to: 'ink'; ink: Float32Array; soft: boolean }
  | { to: 'strike'; limb: number; at: number }
  | { to: 'hand'; x?: number; y?: number; want: number }
  /** Hold the light as it is; `slow` only on a machine that has been late with it. */
  | { to: 'hold'; on: boolean | 'slow' }
  | { to: 'still' | 'hide'; on: boolean };
/** It has been drawn on `rest` or `wide`; the one looked at was lost and may come back; there is no light on this machine. */
export type Said = Pane | 'lost' | 'none';

export { HAND };
