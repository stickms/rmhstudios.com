/**
 * The nebula's sky painter, off the main thread (./fog.ts): one painting per request, returned as an `ImageBitmap`
 * (transferred, not copied). Typed through a hand-written view of the worker global, as the repo's other workers are
 * (components/rmhtech/lab/compose.worker.ts). A worker without `OffscreenCanvas` answers `image: null` and the page
 * paints the sky itself.
 */
import { paintFogSteps, type FogReply, type FogRequest } from './fog';

interface WorkerScope {
  postMessage: (message: FogReply, transfer?: Transferable[]) => void;
  addEventListener: (type: 'message', listener: (event: { data: FogRequest }) => void) => void;
}

const scope = globalThis as unknown as WorkerScope;

scope.addEventListener('message', ({ data }) => {
  if (typeof OffscreenCanvas === 'undefined') {
    scope.postMessage({ id: data.id, image: null });
    return;
  }
  try {
    const job = paintFogSteps((w, h) => new OffscreenCanvas(w, h), data.w, data.h, data.seats);
    let r = job.next();
    while (!r.done) r = job.next();
    const image = (r.value as OffscreenCanvas).transferToImageBitmap();
    scope.postMessage({ id: data.id, image }, [image]);
  } catch {
    scope.postMessage({ id: data.id, image: null });
  }
});
