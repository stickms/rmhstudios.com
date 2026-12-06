/**
 * The MJify worker: one WASM instance running solves, drawing sessions and GIF exports. Every job is an async loop
 * that runs one slice, posts its event and then waits for a MessageChannel tick, so `cancel` and drawing updates are
 * received between slices without terminating the worker. Result buffers are copies out of WASM memory and are
 * transferred. Typed through a hand-written view of the worker global; it never touches `document` or `window`.
 */
import { ALGORITHM_FAST, ALGORITHM_OPTIMAL } from './abi';
import {
  DRAW_BLANK,
  DRAW_SIDE,
  GIF_MAX_FRAMES,
  GIF_SLICE_FRAMES,
  PREVIEW_MAX_PER_SECOND,
  SOLVER_SEED,
  SOLVE_SLICE_FAST,
  SOLVE_SLICE_OPTIMAL,
} from './constants';
import { instantiateCore } from './core';
import type { Core, DrawInput, GifInput, SolveInput, WorkerEvent, WorkerRequest } from './types';

interface WorkerScope {
  postMessage: (message: WorkerEvent, transfer?: Transferable[]) => void;
  addEventListener: (type: 'message', listener: (event: { data: WorkerRequest }) => void) => void;
}

const scope = globalThis as unknown as WorkerScope;

const PREVIEW_INTERVAL_MS = 1000 / PREVIEW_MAX_PER_SECOND;
const DRAW_CELLS = DRAW_SIDE * DRAW_SIDE;

interface Job {
  cancelled: boolean;
  /** The latest drawing-session state; copied into WASM memory at the next tick. */
  draw?: { colors: Uint8Array; strokeIds: Uint32Array; dirty: boolean };
  /** A drawing session that has gone idle waits on this; draw-update and cancel resolve it. */
  wake?: { promise: Promise<void>; resolve: () => void };
}

function wakeJob(state: Job): void {
  const wake = state.wake;
  state.wake = undefined;
  wake?.resolve();
}

function waitForWake(state: Job): Promise<void> {
  if (!state.wake) {
    let resolve = () => {};
    const promise = new Promise<void>((done) => {
      resolve = done;
    });
    state.wake = { promise, resolve };
  }
  return state.wake.promise;
}

let core: Core | null = null;
const jobs = new Map<number, Job>();

// One channel serves every job: each tick posts one message and one waiter is released per message.
const channel = new MessageChannel();
const waiters: Array<() => void> = [];
channel.port1.onmessage = () => {
  waiters.shift()?.();
};

function tick(): Promise<void> {
  return new Promise((resolve) => {
    waiters.push(resolve);
    channel.port2.postMessage(null);
  });
}

function post(event: WorkerEvent, transfer?: Transferable[]): void {
  scope.postMessage(event, transfer);
}

/** An exact-size copy of `view`'s bytes, ready to transfer. */
function copyOf<T extends Uint8Array | Uint32Array>(view: T): T {
  return view.slice() as T;
}

async function runSolve(job: number, state: Job, input: SolveInput, c: Core): Promise<void> {
  const { exports } = c;
  const n = input.side;
  const cells = n * n;
  let srcPtr = 0;
  let tgtPtr = 0;
  let wPtr = 0;
  let handle = 0;
  let previewPtr = 0;
  try {
    srcPtr = c.copyIn(input.source);
    tgtPtr = c.copyIn(input.target);
    wPtr = c.copyIn(input.weights);
    handle = exports.solver_new(
      n,
      srcPtr,
      tgtPtr,
      wPtr,
      input.proximity,
      input.algorithm === 'optimal' ? ALGORITHM_OPTIMAL : ALGORITHM_FAST,
      input.swapsPerPixel,
      SOLVER_SEED,
    );
    if (handle === 0) throw new Error('the solver refused its input');
  } finally {
    // The core copied what it keeps.
    c.free(srcPtr, input.source.byteLength);
    c.free(tgtPtr, input.target.byteLength);
    c.free(wPtr, input.weights.byteLength);
  }
  try {
    const optimal = input.algorithm === 'optimal';
    const slice = optimal ? SOLVE_SLICE_OPTIMAL : SOLVE_SLICE_FAST;
    if (input.preview) previewPtr = c.alloc(cells * 3);
    const started = performance.now();
    let lastPreview = -Infinity;
    let iterations = 0;
    let deadlineHit = false;
    for (;;) {
      if (state.cancelled) {
        post({ type: 'cancelled', job });
        return;
      }
      const done = exports.solver_step(handle, slice) === 1;
      iterations += slice;
      const now = performance.now();
      if (!done && !optimal && input.deadlineMs !== undefined && now - started >= input.deadlineMs) {
        deadlineHit = true;
      }
      let preview: Uint8Array | null = null;
      if (input.preview && now - lastPreview >= PREVIEW_INTERVAL_MS) {
        lastPreview = now;
        exports.solver_preview(handle, previewPtr);
        preview = copyOf(c.u8(previewPtr, cells * 3));
      }
      post(
        { type: 'progress', job, value: exports.solver_progress(handle), preview },
        preview ? [preview.buffer] : undefined,
      );
      if (done || deadlineHit) break;
      await tick();
    }
    const assignments = copyOf(c.u32(exports.solver_assignments(handle), cells));
    post({ type: 'solved', job, assignments, iterations, ms: performance.now() - started, deadlineHit }, [
      assignments.buffer,
    ]);
  } finally {
    c.free(previewPtr, cells * 3);
    exports.solver_free(handle);
  }
}

async function runGif(job: number, state: Job, input: GifInput, c: Core): Promise<void> {
  const { exports } = c;
  let srcPtr = 0;
  let asgPtr = 0;
  let handle = 0;
  try {
    srcPtr = c.copyIn(input.source);
    asgPtr = c.copyIn(input.assignments);
    handle = exports.gif_new(input.side, srcPtr, asgPtr, input.reverse ? 1 : 0);
    if (handle === 0) throw new Error('the GIF encoder refused its input');
  } finally {
    c.free(srcPtr, input.source.byteLength);
    c.free(asgPtr, input.assignments.byteLength);
  }
  try {
    for (;;) {
      if (state.cancelled) {
        post({ type: 'cancelled', job });
        return;
      }
      const done = exports.gif_step(handle, GIF_SLICE_FRAMES) === 1;
      post({ type: 'gif-progress', job, frames: exports.gif_frames(handle), total: GIF_MAX_FRAMES });
      if (done) break;
      await tick();
    }
    const bytes = copyOf(c.u8(exports.gif_bytes(handle), exports.gif_len(handle)));
    post({ type: 'gif-done', job, bytes }, [bytes.buffer]);
  } finally {
    exports.gif_free(handle);
  }
}

async function runDraw(job: number, state: Job, input: DrawInput, c: Core): Promise<void> {
  const { exports } = c;
  let tgtPtr = 0;
  let wPtr = 0;
  let handle = 0;
  try {
    tgtPtr = c.copyIn(input.target);
    wPtr = c.copyIn(input.weights);
    handle = exports.draw_new(tgtPtr, wPtr, input.proximity, SOLVER_SEED);
    if (handle === 0) throw new Error('the drawing solver refused its input');
  } finally {
    c.free(tgtPtr, input.target.byteLength);
    c.free(wPtr, input.weights.byteLength);
  }
  // The live colors and stroke ids the solver reads each generation, allocated once and rewritten in place.
  const colorsPtr = c.alloc(DRAW_CELLS * 3);
  const idsPtr = c.alloc(DRAW_CELLS * 4);
  try {
    c.u8(colorsPtr, DRAW_CELLS * 3).fill(DRAW_BLANK & 255);
    c.u32(idsPtr, DRAW_CELLS).fill(0);
    let lastPost = -Infinity;
    let unsent = false;
    // Consecutive generations that neither applied an update nor changed anything.
    let quiet = 0;
    const postAssignments = (now: number): void => {
      lastPost = now;
      unsent = false;
      const assignments = copyOf(c.u32(exports.draw_assignments(handle), DRAW_CELLS));
      post({ type: 'draw-assignments', job, assignments }, [assignments.buffer]);
    };
    while (!state.cancelled) {
      const pending = state.draw;
      let applied = false;
      if (pending?.dirty) {
        pending.dirty = false;
        applied = true;
        c.u8(colorsPtr, DRAW_CELLS * 3).set(pending.colors);
        c.u32(idsPtr, DRAW_CELLS).set(pending.strokeIds);
      }
      const moved = exports.draw_step(handle, colorsPtr, idsPtr) > 0;
      if (moved) unsent = true;
      quiet = applied || moved ? 0 : quiet + 1;
      const now = performance.now();
      if (unsent && now - lastPost >= PREVIEW_INTERVAL_MS) postAssignments(now);
      if (quiet >= 2) {
        // Settled: flush the last result, then sleep until the next update or a cancel.
        if (unsent) postAssignments(now);
        await waitForWake(state);
      } else {
        await tick();
      }
    }
    post({ type: 'cancelled', job });
  } finally {
    c.free(colorsPtr, DRAW_CELLS * 3);
    c.free(idsPtr, DRAW_CELLS * 4);
    exports.draw_free(handle);
  }
}

function start(job: number, run: (state: Job, c: Core) => Promise<void>): void {
  if (!core) {
    post({ type: 'error', job, message: 'the worker has not been initialised' });
    return;
  }
  const state: Job = { cancelled: false };
  jobs.set(job, state);
  run(state, core)
    .catch((error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      // A trap leaves the instance in an unknown state: report it as the worker's, not the job's.
      post({ type: 'error', job: error instanceof WebAssembly.RuntimeError ? 0 : job, message });
    })
    .finally(() => {
      jobs.delete(job);
    });
}

scope.addEventListener('message', (event) => {
  const request = event.data;
  switch (request.type) {
    case 'init':
      instantiateCore(request.module).then(
        (instance) => {
          core = instance;
          post({ type: 'ready' });
        },
        (error: unknown) => {
          post({ type: 'error', job: 0, message: error instanceof Error ? error.message : String(error) });
        },
      );
      return;
    case 'solve':
      start(request.job, (state, c) => runSolve(request.job, state, request, c));
      return;
    case 'gif':
      start(request.job, (state, c) => runGif(request.job, state, request, c));
      return;
    case 'draw-start':
      start(request.job, (state, c) => runDraw(request.job, state, request, c));
      return;
    case 'draw-update': {
      const state = jobs.get(request.job);
      if (state) {
        state.draw = { colors: request.colors, strokeIds: request.strokeIds, dirty: true };
        wakeJob(state);
      }
      return;
    }
    case 'cancel': {
      const state = jobs.get(request.job);
      if (state) {
        state.cancelled = true;
        wakeJob(state);
      }
      return;
    }
  }
});
