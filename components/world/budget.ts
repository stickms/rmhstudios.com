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

  /**
   * A frame's work took `ms` on the main thread, and the GPU lagged (true), kept up (false) or is not known yet (null,
   * `GpuWatch`); true when the pixel ratio should step down now. Long work or a lagging GPU counts a slow frame; light
   * work with the GPU keeping up ends the run; light work with nothing known from the GPU leaves the run as it is.
   */
  frame(ms: number, gpu: boolean | null = false): boolean {
    if (this.skip > 0) {
      this.skip--;
      return false;
    }
    if (ms > SLOW_FRAME_MS || gpu === true) this.run++;
    else if (gpu === false) this.run = 0;
    else return false;
    if (this.run < SLOW_RUN) return false;
    this.run = 0;
    this.skip = SETTLE_FRAMES;
    return true;
  }
}

/** Timer queries in flight at most: past this many (their results not coming back) no new one is begun. */
const QUERIES_MAX = 8;
/** Fences in flight at most: past this many the oldest is let go, no verdict. */
const FENCES_MAX = 3;

/**
 * Whether the GPU keeps up, never waiting on it. WebGL hands the drawing to another thread or process, so the frame
 * loop's own time misses a fill-bound GPU (a phone at a high pixel ratio): its frames arrive late while the loop's work
 * stays light. Each frame `slow` gives a verdict: true (slow), false (fast) or null (nothing known yet), and only a
 * verdict moves `FrameWatch`. With `EXT_disjoint_timer_query_webgl2` each frame's drawing is timed on the GPU and read
 * back frames later: over `SLOW_FRAME_MS` is slow (a reading the GPU marked disjoint drops everything in flight,
 * unknown). Without it, a fence after each frame's drawing is checked at the start of later frames with a zero
 * timeout: reached, fast; still not reached once `SLOW_FRAME_MS` old, slow; younger, unknown (it is checked again).
 * Without either, the GPU is never slow and the loop's own time decides.
 */
export class GpuWatch {
  readonly kind: 'timer' | 'fence' | 'none';
  private readonly gl: WebGL2RenderingContext | null;
  private readonly timer: { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number } | null;
  private queries: WebGLQuery[] = [];
  private open: WebGLQuery | null = null;
  private fences: { sync: WebGLSync; at: number }[] = [];

  constructor(gl: WebGL2RenderingContext | null) {
    this.gl = gl;
    this.timer = (gl?.getExtension('EXT_disjoint_timer_query_webgl2') as { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number } | null) ?? null;
    this.kind = this.timer ? 'timer' : typeof gl?.fenceSync === 'function' ? 'fence' : 'none';
  }

  /** Before the frame's drawing. */
  begin(): void {
    const { gl, timer } = this;
    if (!gl || !timer || this.open || this.queries.length >= QUERIES_MAX) return;
    const q = gl.createQuery();
    if (!q) return;
    gl.beginQuery(timer.TIME_ELAPSED_EXT, q);
    this.open = q;
  }

  /** After the frame's drawing, at `now` ms. */
  end(now: number): void {
    const { gl, timer } = this;
    if (!gl) return;
    if (timer) {
      if (!this.open) return;
      gl.endQuery(timer.TIME_ELAPSED_EXT);
      this.queries.push(this.open);
      this.open = null;
    } else if (this.kind === 'fence') {
      const sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      if (!sync) return;
      this.fences.push({ sync, at: now });
      while (this.fences.length > FENCES_MAX) gl.deleteSync(this.fences.shift()!.sync);
    }
  }

  /** At the start of a frame, at `now` ms: whether the GPU lagged (true), kept up (false), or nothing is known (null). Never waits. */
  slow(now: number): boolean | null {
    const { gl, timer } = this;
    if (!gl || this.kind === 'none') return false;
    let verdict: boolean | null = null;
    if (timer) {
      const ready: WebGLQuery[] = [];
      for (const q of this.queries) {
        if (!gl.getQueryParameter(q, gl.QUERY_RESULT_AVAILABLE)) break;
        ready.push(q);
      }
      // Read once a frame: a disjoint event (the GPU's clock jumped) makes every reading in flight meaningless.
      if (gl.getParameter(timer.GPU_DISJOINT_EXT)) {
        for (const q of this.queries) gl.deleteQuery(q);
        this.queries = [];
        return null;
      }
      for (const q of ready) {
        const ms = (gl.getQueryParameter(q, gl.QUERY_RESULT) as number) / 1e6;
        gl.deleteQuery(q);
        verdict = verdict === true || ms > SLOW_FRAME_MS;
      }
      this.queries = this.queries.slice(ready.length);
      return verdict;
    }
    const left: { sync: WebGLSync; at: number }[] = [];
    for (const f of this.fences) {
      const status = gl.clientWaitSync(f.sync, 0, 0);
      const reached = status === gl.ALREADY_SIGNALED || status === gl.CONDITION_SATISFIED;
      if (reached || status === gl.WAIT_FAILED) {
        gl.deleteSync(f.sync);
        if (reached) verdict = verdict === true ? true : false;
      } else if (now - f.at >= SLOW_FRAME_MS) {
        gl.deleteSync(f.sync);
        verdict = true;
      } else left.push(f);
    }
    this.fences = left;
    return verdict;
  }

  /** Lets go of everything in flight (the world disposed). */
  dispose(): void {
    const { gl } = this;
    if (!gl) return;
    if (this.open && this.timer) gl.endQuery(this.timer.TIME_ELAPSED_EXT);
    for (const q of this.open ? [...this.queries, this.open] : this.queries) gl.deleteQuery(q);
    for (const f of this.fences) gl.deleteSync(f.sync);
    this.queries = [];
    this.open = null;
    this.fences = [];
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
