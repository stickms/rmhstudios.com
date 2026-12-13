/**
 * Starts a tool's engine in a Web Worker, or on the main thread when there is none (server render, an old webview, a
 * policy that forbids worker scripts). Both paths speak the same messages, so a tool never knows which it got.
 *
 * The `new Worker(new URL(...), { type: 'module' })` form is the one the bundler recognises; it stays written out
 * literally in each function or the worker chunk is never emitted.
 */
import type { ComposeIn, ComposeOut, EvolveIn, EvolveOut } from './protocol';

export interface EngineLink<In, Out> {
  send: (msg: In) => void;
  dispose: () => void;
  readonly mode: 'worker' | 'inline';
  /** Set by the caller; receives every message from the engine. */
  onMessage: (msg: Out) => void;
}

function link<In, Out>(
  worker: Worker | null,
  inline: () => Promise<{ onMessage: (m: In) => void; dispose: () => void }>,
  setPost: (post: (m: Out) => void) => void,
): EngineLink<In, Out> {
  const l: EngineLink<In, Out> = {
    mode: worker ? 'worker' : 'inline',
    onMessage: () => {},
    send: () => {},
    dispose: () => {},
  };
  if (worker) {
    worker.onmessage = (e: MessageEvent<Out>) => l.onMessage(e.data);
    l.send = (m) => worker.postMessage(m);
    l.dispose = () => worker.terminate();
    return l;
  }
  // Inline: messages sent before the host module arrives are queued.
  const queue: In[] = [];
  let host: { onMessage: (m: In) => void; dispose: () => void } | null = null;
  let disposed = false;
  setPost((m) => l.onMessage(m));
  void inline().then((h) => {
    if (disposed) return h.dispose();
    host = h;
    for (const m of queue.splice(0)) h.onMessage(m);
  });
  l.send = (m) => (host ? host.onMessage(m) : queue.push(m));
  l.dispose = () => {
    disposed = true;
    host?.dispose();
  };
  return l;
}

export function startCompose(): EngineLink<ComposeIn, ComposeOut> {
  let worker: Worker | null = null;
  try {
    if (typeof Worker !== 'undefined') {
      worker = new Worker(new URL('./compose.worker.ts', import.meta.url), { type: 'module', name: 'lab-compose' });
    }
  } catch {
    worker = null;
  }
  let post: (m: ComposeOut) => void = () => {};
  return link<ComposeIn, ComposeOut>(
    worker,
    async () => (await import('./composeHost')).createComposeHost((m) => post(m)),
    (p) => (post = p),
  );
}

export function startEvolve(): EngineLink<EvolveIn, EvolveOut> {
  let worker: Worker | null = null;
  try {
    if (typeof Worker !== 'undefined') {
      worker = new Worker(new URL('./evolve.worker.ts', import.meta.url), { type: 'module', name: 'lab-evolve' });
    }
  } catch {
    worker = null;
  }
  let post: (m: EvolveOut) => void = () => {};
  return link<EvolveIn, EvolveOut>(
    worker,
    async () => (await import('./evolveHost')).createEvolveHost((m) => post(m)),
    (p) => (post = p),
  );
}
