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

/** What `worldRenderer` (engine.ts) throws on a device that cannot carry the world (lib/world/where.ts `deviceCarries`): expected, quiet. */
export const UNFIT = 'world: this device cannot carry the world';

/** The highest pixel ratio the world draws at: 2 on a touch screen, 1.75 with a mouse. */
export const DPR_MAX_TOUCH = 2;
export const DPR_MAX_FINE = 1.75;
/** The lowest it steps down to when frames run long. */
export const DPR_MIN = 1;
/**
 * Frames whose work runs over this (ms), `SLOW_RUN` in a row, make the pixel ratio step down: the frame loop's own time
 * on the main thread, or the GPU's (`GpuWatch`), which the main thread does not wait for. Not the time between frames:
 * a display or a battery saver that holds the loop at 30 Hz is not slow.
 */
export const SLOW_FRAME_MS = 24;
export const SLOW_RUN = 30;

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

/** Frames not counted after a step down (or the loop's start), while the new drawing buffer settles in. */
export const SETTLE_FRAMES = 10;

/**
 * Watches the frames' work and says when to step the pixel ratio down: after `SLOW_RUN` frames in a row each over
 * `SLOW_FRAME_MS`. It only ever steps down, and after each step it lets `SETTLE_FRAMES` go uncounted, then counts again.
 */
export class FrameWatch {
  private run = 0;
  private skip = SETTLE_FRAMES;

  /** A frame's work took `ms` on the main thread, and the GPU did or did not lag (`GpuWatch`); true when the pixel ratio should step down now. */
  frame(ms: number, gpuSlow = false): boolean {
    if (this.skip > 0) {
      this.skip--;
      return false;
    }
    this.run = ms > SLOW_FRAME_MS || gpuSlow ? this.run + 1 : 0;
    if (this.run < SLOW_RUN) return false;
    this.run = 0;
    this.skip = SETTLE_FRAMES;
    return true;
  }
}

/** Timer queries in flight past this many: the GPU is that many frames behind, which is slow whatever they come to. */
const QUERIES_BEHIND = 3;

/**
 * Whether the GPU keeps up, never waiting on it. WebGL hands the drawing to another thread or process, so the frame
 * loop's own time misses a fill-bound GPU (a phone at a high pixel ratio): its frames arrive late while the loop's work
 * stays light. With `EXT_disjoint_timer_query_webgl2` each frame's drawing is timed on the GPU, read back frames later,
 * and a frame over `SLOW_FRAME_MS` is slow. Without it, a fence after each frame's drawing is checked at the start of
 * the next with a zero timeout: one the GPU has not reached by then is slow. Without either, only the loop's own time
 * counts (`FrameWatch`).
 */
export class GpuWatch {
  readonly kind: 'timer' | 'fence' | 'none';
  private readonly gl: WebGL2RenderingContext | null;
  private readonly timer: { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number } | null;
  private queries: WebGLQuery[] = [];
  private open: WebGLQuery | null = null;
  private fence: WebGLSync | null = null;

  constructor(gl: WebGL2RenderingContext | null) {
    this.gl = gl;
    this.timer = (gl?.getExtension('EXT_disjoint_timer_query_webgl2') as { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number } | null) ?? null;
    this.kind = this.timer ? 'timer' : typeof gl?.fenceSync === 'function' ? 'fence' : 'none';
  }

  /** Before the frame's drawing. */
  begin(): void {
    const { gl, timer } = this;
    if (!gl || !timer || this.open) return;
    const q = gl.createQuery();
    if (!q) return;
    gl.beginQuery(timer.TIME_ELAPSED_EXT, q);
    this.open = q;
  }

  /** After the frame's drawing. */
  end(): void {
    const { gl, timer } = this;
    if (!gl) return;
    if (timer) {
      if (!this.open) return;
      gl.endQuery(timer.TIME_ELAPSED_EXT);
      this.queries.push(this.open);
      this.open = null;
    } else if (this.kind === 'fence' && !this.fence) {
      this.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    }
  }

  /** At the start of a frame: whether the GPU lagged on the frames read back since the last call. Never waits. */
  slow(): boolean {
    const { gl, timer } = this;
    if (!gl) return false;
    if (timer) {
      let slow = this.queries.length > QUERIES_BEHIND;
      while (this.queries.length > 0) {
        const q = this.queries[0];
        if (!gl.getQueryParameter(q, gl.QUERY_RESULT_AVAILABLE)) break;
        const disjoint = gl.getParameter(timer.GPU_DISJOINT_EXT) as boolean;
        const ns = gl.getQueryParameter(q, gl.QUERY_RESULT) as number;
        this.queries.shift();
        gl.deleteQuery(q);
        if (!disjoint && ns / 1e6 > SLOW_FRAME_MS) slow = true;
      }
      return slow;
    }
    const f = this.fence;
    if (!f) return false;
    this.fence = null;
    const status = gl.clientWaitSync(f, 0, 0);
    gl.deleteSync(f);
    return status === gl.TIMEOUT_EXPIRED;
  }

  /** Lets go of everything in flight (the world disposed). */
  dispose(): void {
    const { gl } = this;
    if (!gl) return;
    if (this.open && this.timer) gl.endQuery(this.timer.TIME_ELAPSED_EXT);
    for (const q of this.open ? [...this.queries, this.open] : this.queries) gl.deleteQuery(q);
    if (this.fence) gl.deleteSync(this.fence);
    this.queries = [];
    this.open = null;
    this.fence = null;
  }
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
