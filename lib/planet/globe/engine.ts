/** The page's end of the light's worker (worker.ts). It is started once and goes on through every page of the document. */
import type { Said, Told } from './pose';

let worker: Worker | null | undefined;
let hear: ((said: Said) => void) | undefined;

export const canDraw = (): boolean =>
  worker !== null && 'OffscreenCanvas' in window && 'transferControlToOffscreen' in HTMLCanvasElement.prototype;

/** There is no light here: the still picture stays, and only the names move. */
function none(): void {
  worker?.terminate();
  worker = null;
  hear?.('none');
}

export function tell(told: Told, move: Transferable[] = []): void {
  if (worker === undefined) {
    worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }: MessageEvent<Said>) => (data === 'none' ? none() : hear?.(data));
    worker.onerror = none;
    document.addEventListener('visibilitychange', () => tell({ to: 'hide', on: document.hidden }));
  }
  worker?.postMessage(told, move);
}

export function listen(run: (said: Said) => void): void {
  hear = run;
}
