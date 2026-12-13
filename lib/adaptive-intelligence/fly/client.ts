/**
 * The page's handle on the brain worker: one worker per simulator, created when the reader starts it and terminated
 * when the simulator unmounts. Commands are typed (protocol.ts); every message from the worker goes to `onMessage`.
 */
import type { FromWorker, ToWorker } from './protocol';

export interface BrainClient {
  send(msg: ToWorker): void;
  terminate(): void;
}

export function createBrainClient(onMessage: (msg: FromWorker) => void, onError: (message: string) => void): BrainClient {
  const worker = new Worker(new URL('./fly.worker.ts', import.meta.url), { type: 'module' });
  worker.addEventListener('message', (e: MessageEvent<FromWorker>) => onMessage(e.data));
  worker.addEventListener('error', (e) => onError(e.message || 'The brain worker stopped.'));
  return {
    send: (msg) => worker.postMessage(msg),
    terminate: () => worker.terminate(),
  };
}
