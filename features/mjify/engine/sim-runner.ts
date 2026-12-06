/**
 * The page-side sim instance and its frame loop. This is the only file of the feature that requests animation
 * frames. The loop exists only while a play or a return is in flight or keepAlive is set, and ends itself otherwise
 * (a settled sim, or SIM_MAX_SECONDS), so a resting page costs nothing.
 */
import { SIM_MAX_SECONDS, SIM_MAX_STEPS_PER_FRAME, SIM_REST_EPSILON, SIM_REST_FRAMES, SIM_STEP_MS } from './constants';
import type { Core, FrameScheduler, SimFrame, SimRunner } from './types';

/** Remaining distance (sim units) under which a return counts as arrived: a sixteenth of a cell at 128 x 1024. */
const RETURN_DONE_DISTANCE = 0.5;

function windowScheduler(): FrameScheduler {
  return {
    request: (callback) => requestAnimationFrame(callback),
    cancel: (id) => cancelAnimationFrame(id),
  };
}

export function createSimRunner(core: Core, side: number, space: number, scheduler?: FrameScheduler): SimRunner {
  const { exports } = core;
  const frames = scheduler ?? windowScheduler();
  const handle = exports.sim_new(side, space);
  if (handle === 0) throw new Error('mjify sim refused its grid');
  const cellCount = side * side;

  let disposed = false;
  // Bumped by startLoop, stop and dispose: a callback that changed it has taken over the loop's fate.
  let generation = 0;
  let frameId: number | null = null;
  let mode: 'play' | 'return' = 'play';
  let keepAlive = false;
  // Frame clock: `started` is false until the first frame of a loop run, which runs exactly one step.
  let started = false;
  let startTime = 0;
  let lastTime = 0;
  let accumulated = 0;
  let quietFrames = 0;
  // A return in flight.
  let returnK = 0;
  let returnMaxSteps = 0;
  let returnSteps = 0;
  let returnStart = -1;
  let returnResolve: (() => void) | null = null;

  // Reused for every onFrame call: the loop allocates nothing per frame. Consumers read it synchronously.
  const frame: SimFrame = { rest: 0, progress: 0, returning: 0 };

  function cancelFrame(): void {
    if (frameId !== null) {
      frames.cancel(frameId);
      frameId = null;
    }
  }

  function settleReturn(): void {
    const resolve = returnResolve;
    returnResolve = null;
    resolve?.();
  }

  function startLoop(): void {
    generation++;
    cancelFrame();
    started = false;
    quietFrames = 0;
    frameId = frames.request(tick);
  }

  function emit(rest: number, returning: number): void {
    frame.rest = rest;
    frame.progress = exports.sim_progress(handle);
    frame.returning = returning;
    runner.onFrame?.(frame);
  }

  function tick(time: number): void {
    frameId = null;
    if (disposed) return;

    let steps: number;
    if (!started) {
      started = true;
      startTime = time;
      lastTime = time;
      accumulated = 0;
      steps = 1;
    } else {
      accumulated += time - lastTime;
      lastTime = time;
      if (accumulated < 0) accumulated = 0;
      steps = Math.floor(accumulated / SIM_STEP_MS);
      if (mode === 'play' && steps > SIM_MAX_STEPS_PER_FRAME) {
        // A late play frame catches up a little and forgets the rest, so a returning tab does not fast-forward. A
        // return is bounded by returnMaxSteps instead, so it owes every step and ends in time at any frame rate.
        steps = SIM_MAX_STEPS_PER_FRAME;
        accumulated = 0;
      } else {
        accumulated -= steps * SIM_STEP_MS;
      }
    }

    if (mode === 'return') {
      if (steps > 0) {
        const before = generation;
        const finished = stepReturn(steps);
        if (finished || generation !== before) return;
      }
      frameId = frames.request(tick);
      return;
    }

    if (steps > 0) {
      const rest = exports.sim_step(handle, steps);
      quietFrames = rest < SIM_REST_EPSILON ? quietFrames + 1 : 0;
      const before = generation;
      emit(rest, 0);
      if (generation !== before) return;
    }
    if (!keepAlive && (quietFrames >= SIM_REST_FRAMES || time - startTime >= SIM_MAX_SECONDS * 1000)) {
      started = false;
      // Whatever the callback asked for stands: nothing is requested after it.
      runner.onSettled?.();
      return;
    }
    frameId = frames.request(tick);
  }

  /** Runs `steps` return steps; true when the return finished (the loop is then over). */
  function stepReturn(steps: number): boolean {
    let remaining = 0;
    for (let i = 0; i < steps; i++) {
      remaining = exports.sim_return_step(handle, returnK);
      if (returnStart < 0) returnStart = remaining;
      returnSteps++;
      if (remaining < RETURN_DONE_DISTANCE || returnSteps >= returnMaxSteps) {
        exports.sim_return_step(handle, 1);
        started = false;
        mode = 'play';
        // Taken before the callback: a return the callback starts has its own resolver.
        const resolve = returnResolve;
        returnResolve = null;
        emit(0, 0);
        resolve?.();
        return true;
      }
    }
    emit(remaining, returnStart > 0 ? remaining / returnStart : 0);
    return false;
  }

  const runner: SimRunner = {
    side,
    space,
    positions() {
      if (disposed) return new Float32Array(0);
      return core.f32(exports.sim_positions(handle), cellCount * 2);
    },
    setAssignments(assignments) {
      if (disposed) return;
      const ptr = core.copyIn(assignments);
      try {
        exports.sim_set_assignments(handle, ptr);
      } finally {
        core.free(ptr, assignments.byteLength);
      }
    },
    setDstForce(dstForce) {
      if (disposed) return;
      exports.sim_set_dst_force(handle, dstForce);
    },
    play(reverse) {
      if (disposed) return;
      settleReturn();
      mode = 'play';
      exports.sim_prepare_play(handle, reverse ? 1 : 0);
      startLoop();
    },
    returnHome(k, maxSteps) {
      if (disposed) return Promise.resolve();
      settleReturn();
      mode = 'return';
      returnK = k;
      returnMaxSteps = maxSteps;
      returnSteps = 0;
      returnStart = -1;
      return new Promise<void>((resolve) => {
        returnResolve = resolve;
        startLoop();
      });
    },
    paint(index, dstForce, strokeId) {
      if (disposed) return;
      exports.sim_paint(handle, index, dstForce, strokeId);
    },
    setKeepAlive(on) {
      if (disposed || keepAlive === on) return;
      keepAlive = on;
      if (on) {
        if (frameId === null) {
          mode = 'play';
          startLoop();
        }
      } else {
        // The loop now runs on its normal terms; give it a full window to settle from here.
        quietFrames = 0;
        startTime = lastTime;
      }
    },
    onFrame: null,
    onSettled: null,
    get running() {
      return frameId !== null;
    },
    stop() {
      if (disposed) return;
      generation++;
      cancelFrame();
      started = false;
      settleReturn();
    },
    dispose() {
      if (disposed) return;
      runner.stop();
      disposed = true;
      generation++;
      exports.sim_free(handle);
      runner.onFrame = null;
      runner.onSettled = null;
    },
  };
  return runner;
}
