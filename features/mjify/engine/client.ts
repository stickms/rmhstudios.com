/**
 * Promise client for the MJify worker: one worker per page, created on first use. Jobs are independent and keyed by
 * a counter; events are routed by job id, so a cancelled job's late events never reach a newer job's callbacks.
 */
import { loadCoreModule } from './core-loader';
import { handled } from './handled';
import type {
  DrawInput,
  DrawSession,
  GifInput,
  JobHandle,
  MjifyClient,
  SolveInput,
  SolveResult,
  WorkerEvent,
  WorkerRequest,
} from './types';

interface WorkerState {
  worker: Worker;
  /** Resolves when the worker has instantiated the module; rejects when it is lost first. */
  ready: Promise<void>;
  markReady: () => void;
  markLost: (error: Error) => void;
  /** Jobs running on this worker. */
  jobs: Set<number>;
}

interface JobEntry {
  state: WorkerState;
  /** An optimal solve cannot be cancelled by message (one row runs for seconds): cancel terminates the worker. */
  killOnCancel: boolean;
  /** Set by cancel(): callbacks are no longer called. */
  cancelled: boolean;
  settled: boolean;
  /** The request has been posted to the worker. */
  sent: boolean;
  resolve: (value: never | null) => void;
  reject: (error: Error) => void;
  onProgress?: (value: number, preview: Uint8Array | null) => void;
  onGifProgress?: (frames: number, total: number) => void;
  onAssignments?: (assignments: Uint32Array) => void;
  /** Runs right after the request is posted. */
  onSent?: () => void;
}

let current: WorkerState | null = null;
let nextJob = 1;
const entries = new Map<number, JobEntry>();

function settle(job: number, entry: JobEntry): void {
  entry.settled = true;
  entries.delete(job);
  entry.state.jobs.delete(job);
}

/** Drop a worker: `error` rejects its running jobs, null (a deliberate termination) resolves them null. */
function dropWorker(state: WorkerState, error: Error | null): void {
  if (current === state) current = null;
  state.worker.terminate();
  state.markLost(error ?? new Error('the MJify worker was stopped'));
  for (const job of [...state.jobs]) {
    const entry = entries.get(job);
    if (!entry) continue;
    settle(job, entry);
    if (error && !entry.cancelled) entry.reject(error);
    else entry.resolve(null);
  }
}

function onWorkerEvent(state: WorkerState, event: WorkerEvent): void {
  switch (event.type) {
    case 'ready':
      state.markReady();
      return;
    case 'progress':
    case 'gif-progress':
    case 'draw-assignments': {
      const entry = entries.get(event.job);
      if (!entry || entry.cancelled) return;
      if (event.type === 'progress') entry.onProgress?.(event.value, event.preview);
      else if (event.type === 'gif-progress') entry.onGifProgress?.(event.frames, event.total);
      else entry.onAssignments?.(event.assignments);
      return;
    }
    case 'error': {
      if (event.job === 0) {
        dropWorker(state, new Error(event.message));
        return;
      }
      const entry = entries.get(event.job);
      if (!entry) return;
      settle(event.job, entry);
      if (entry.cancelled) entry.resolve(null);
      else entry.reject(new Error(event.message));
      return;
    }
    case 'cancelled':
    case 'solved':
    case 'gif-done': {
      const entry = entries.get(event.job);
      if (!entry) return;
      settle(event.job, entry);
      if (event.type === 'cancelled' || entry.cancelled) entry.resolve(null);
      else if (event.type === 'gif-done') entry.resolve(event.bytes as never);
      else {
        const result: SolveResult = {
          assignments: event.assignments,
          iterations: event.iterations,
          ms: event.ms,
          deadlineHit: event.deadlineHit,
        };
        entry.resolve(result as never);
      }
      return;
    }
  }
}

/** The current worker, or a new one that is already being initialised. Throws when workers are unavailable. */
function ensureWorker(): WorkerState {
  if (current) return current;
  const worker = new Worker(new URL('./mjify.worker.ts', import.meta.url), { type: 'module' });
  let markReady = () => {};
  let markLost = (_error: Error) => {};
  const ready = new Promise<void>((resolve, reject) => {
    markReady = resolve;
    markLost = reject;
  });
  // Callers that await `ready` see the rejection; this keeps it from also surfacing as unhandled.
  handled(ready);
  const state: WorkerState = { worker, ready, markReady, markLost, jobs: new Set() };
  current = state;
  worker.onmessage = (event: MessageEvent<WorkerEvent>) => onWorkerEvent(state, event.data);
  worker.onerror = (event) => dropWorker(state, new Error(event.message || 'the MJify worker failed'));
  worker.onmessageerror = () => dropWorker(state, new Error('the MJify worker sent an unreadable message'));
  loadCoreModule().then(
    (module) => {
      if (current === state) worker.postMessage({ type: 'init', module } satisfies WorkerRequest);
    },
    (error: unknown) => dropWorker(state, error instanceof Error ? error : new Error(String(error))),
  );
  return state;
}

type Callbacks = Pick<JobEntry, 'onProgress' | 'onGifProgress' | 'onAssignments'>;

interface Started<T> extends JobHandle<T> {
  job: number;
  entry: JobEntry | null;
}

/** Register a job and post `request` once the worker is ready. */
function startJob<T>(
  killOnCancel: boolean,
  request: (job: number) => WorkerRequest,
  callbacks: Callbacks,
  onSent?: () => void,
): Started<T> {
  let state: WorkerState;
  try {
    state = ensureWorker();
  } catch (error) {
    const failure = Promise.reject<T | null>(error instanceof Error ? error : new Error(String(error)));
    handled(failure);
    return { job: 0, entry: null, result: failure, cancel() {} };
  }
  const job = nextJob++;
  let entry!: JobEntry;
  const result = new Promise<T | null>((resolve, reject) => {
    entry = {
      state,
      killOnCancel,
      cancelled: false,
      settled: false,
      sent: false,
      resolve: resolve as JobEntry['resolve'],
      reject,
      onSent,
      ...callbacks,
    };
  });
  entries.set(job, entry);
  state.jobs.add(job);
  state.ready.then(
    () => {
      if (entry.settled || entry.cancelled) return;
      state.worker.postMessage(request(job));
      entry.sent = true;
      entry.onSent?.();
    },
    () => {},
  );
  return {
    job,
    entry,
    result,
    cancel() {
      if (entry.settled || entry.cancelled) return;
      entry.cancelled = true;
      if (!entry.sent) {
        // The worker never heard of it.
        settle(job, entry);
        entry.resolve(null);
      } else if (entry.killOnCancel) {
        dropWorker(state, null);
      } else {
        state.worker.postMessage({ type: 'cancel', job } satisfies WorkerRequest);
      }
    },
  };
}

const client: MjifyClient = {
  solve(input: SolveInput, onProgress) {
    return startJob<SolveResult>(input.algorithm === 'optimal', (job) => ({ type: 'solve', job, ...input }), {
      onProgress,
    });
  },

  exportGif(input: GifInput, onProgress) {
    return startJob<Uint8Array>(false, (job) => ({ type: 'gif', job, ...input }), { onGifProgress: onProgress });
  },

  startDrawing(input: DrawInput, onAssignments): DrawSession {
    // An update made before the worker is ready is held (copied: the caller reuses its buffers) and sent after start.
    let held: { colors: Uint8Array; strokeIds: Uint32Array } | null = null;
    const started = startJob<null>(
      false,
      (job) => ({ type: 'draw-start', job, ...input }),
      { onAssignments },
      () => {
        if (held && started.entry) {
          started.entry.state.worker.postMessage({
            type: 'draw-update',
            job: started.job,
            ...held,
          } satisfies WorkerRequest);
        }
        held = null;
      },
    );
    // A drawing job has no result to wait for; a worker failure must not become an unhandled rejection.
    handled(started.result);
    return {
      update(colors, strokeIds) {
        const { entry, job } = started;
        if (!entry || entry.settled || entry.cancelled) return;
        if (entry.sent) {
          entry.state.worker.postMessage({ type: 'draw-update', job, colors, strokeIds } satisfies WorkerRequest);
        } else {
          held = { colors: colors.slice(), strokeIds: strokeIds.slice() };
        }
      },
      stop: started.cancel,
    };
  },

  dispose() {
    if (current) dropWorker(current, null);
  },
};

/** The page's client; resolves once its worker has instantiated the core. */
export async function getMjifyClient(): Promise<MjifyClient> {
  await ensureWorker().ready;
  return client;
}
