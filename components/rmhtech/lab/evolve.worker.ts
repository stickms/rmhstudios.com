/**
 * Evolve's worker: the whole worker is this file. Messages go to the shared host (evolveHost.ts), which posts frames
 * and generation results back.
 */
import { createEvolveHost } from './evolveHost';
import type { EvolveIn, EvolveOut } from './protocol';

interface WorkerScope {
  postMessage: (message: EvolveOut, transfer?: Transferable[]) => void;
  addEventListener: (type: 'message', listener: (event: { data: EvolveIn }) => void) => void;
}

const scope = globalThis as unknown as WorkerScope;
const host = createEvolveHost((msg, transfer) => scope.postMessage(msg, transfer ?? []));
scope.addEventListener('message', (event) => host.onMessage(event.data));
