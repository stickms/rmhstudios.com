/**
 * Compose's worker: the whole worker is this file. Messages go to the shared host (composeHost.ts), which posts frames
 * back. Typed through a hand-written view of the worker global, as the repo's other workers are
 * (features/slice-it/engine/editor/lint.worker.ts).
 */
import { createComposeHost } from './composeHost';
import type { ComposeIn, ComposeOut } from './protocol';

interface WorkerScope {
  postMessage: (message: ComposeOut, transfer?: Transferable[]) => void;
  addEventListener: (type: 'message', listener: (event: { data: ComposeIn }) => void) => void;
}

const scope = globalThis as unknown as WorkerScope;
const host = createComposeHost((msg, transfer) => scope.postMessage(msg, transfer ?? []));
scope.addEventListener('message', (event) => host.onMessage(event.data));
