/**
 * What the world may spend on this device (docs/world.md "Budgets"): pure numbers, shared by the engine and its tests.
 * A touch screen (a phone or a tablet) gets a tighter window of posts, smaller idle slices and a pixel ratio that steps
 * down when frames run long.
 */

import { smooth } from './bend';

/**
 * How tall the layer is for the camera's framing (engine.ts `PITCH_TALL`, `NEAR_TALL`), 0 to 1 by its aspect (height
 * over width): none up to square, all of it from 1.8 (a phone upright), eased between (a tablet upright is about a
 * quarter).
 */
export const tallOf = (aspect: number): number => smooth(1, 1.8, aspect);

/** What `createWorld` throws on a device that cannot carry the world (lib/world/where.ts `deviceCarries`): expected, quiet. */
export const UNFIT = 'world: this device cannot carry the world';

/** The highest pixel ratio the world draws at: 2 on a touch screen, 1.75 with a mouse. */
export const DPR_MAX_TOUCH = 2;
export const DPR_MAX_FINE = 1.75;
/** The lowest it steps down to when frames run long. */
export const DPR_MIN = 1;
/** Frames over this long (ms, the CPU and GPU together) in a run of `SLOW_RUN` make the pixel ratio step down. */
export const SLOW_FRAME_MS = 24;
export const SLOW_RUN = 30;
/** The largest texture side the world uses, whatever the GPU allows. */
export const TEXTURE_MAX = 4096;

/** The pixel ratio to start at: the device's, capped (2 on a touch screen, 1.75 otherwise), never under 1. */
export function pixelRatio(device: number, coarse: boolean): number {
  const cap = coarse ? DPR_MAX_TOUCH : DPR_MAX_FINE;
  return Math.max(DPR_MIN, Math.min(cap, device > 0 ? device : 1));
}

/** One step down from `dpr` once frames have run long: by a quarter, never under `DPR_MIN`; null at the floor. */
export function lowerRatio(dpr: number): number | null {
  if (dpr <= DPR_MIN) return null;
  return Math.max(DPR_MIN, Math.round((dpr - 0.25) * 4) / 4);
}

/**
 * Watches frame times and says when to step the pixel ratio down: after `SLOW_RUN` frames in a row each over
 * `SLOW_FRAME_MS`. It only ever steps down, and starts counting again after each step.
 */
export class FrameWatch {
  private run = 0;

  /** A frame took `ms`; true when the pixel ratio should step down now. */
  frame(ms: number): boolean {
    this.run = ms > SLOW_FRAME_MS ? this.run + 1 : 0;
    if (this.run < SLOW_RUN) return false;
    this.run = 0;
    return true;
  }
}

/** The largest texture side to draw at: the GPU's `MAX_TEXTURE_SIZE`, at most `TEXTURE_MAX`. */
export function textureCap(maxTextureSize: number): number {
  return Math.min(TEXTURE_MAX, maxTextureSize > 0 ? maxTextureSize : TEXTURE_MAX);
}

/** How much of a long page the world holds, and how it builds out of sight. */
export interface Hold {
  /** Past this many blocks the farthest behind are let go. */
  cap: number;
  /** Blocks this many windows behind the camera may go. */
  behind: number;
  /** The longest slice of building out of sight (ms) before the main thread is given back. */
  slice: number;
}

/** A desktop holds 600 blocks and 4 windows behind; a touch screen 240 and 3, building in slices half as long. */
export function holdFor(coarse: boolean): Hold {
  return coarse ? { cap: 240, behind: 3, slice: 4 } : { cap: 600, behind: 4, slice: 8 };
}
