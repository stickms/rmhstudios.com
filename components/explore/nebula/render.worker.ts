/**
 * The nebula's renderer, off the main thread (./engine.ts). The page hands this worker the canvas once
 * (`transferControlToOffscreen`) with the map, then sends what it measures and what the reader does (./protocol.ts);
 * this worker draws on its own frame loop and answers with the links that moved. Typed through a hand-written view of
 * the worker global, as the repo's other workers are (./fog.worker.ts).
 *
 * The page may start this worker before Explore is on screen (a link's intent, ./ref.ts `warmNebula`), so its code is
 * loaded and parsed by the time the stage mounts; it then waits, holding nothing, for `init`.
 */
import { Nebula } from './engine';
import type { NebulaIn, NebulaOut } from './protocol';

interface WorkerScope {
  postMessage: (message: NebulaOut, transfer?: Transferable[]) => void;
  addEventListener: (type: 'message', listener: (event: { data: NebulaIn }) => void) => void;
}

const scope = globalThis as unknown as WorkerScope;
let nebula: Nebula | null = null;

scope.addEventListener('message', ({ data }) => {
  if (data.type === 'init') {
    if (nebula || !data.canvas) return;
    nebula = new Nebula(data.canvas, data.model, data.links, data.env, (message, transfer) =>
      scope.postMessage(message, transfer),
    );
    return;
  }
  nebula?.receive(data);
  if (data.type === 'destroy') nebula = null;
});

// Loaded: the page hands over the canvas only now, so a worker that fails to load leaves the canvas on the page.
scope.postMessage({ type: 'ready' });
