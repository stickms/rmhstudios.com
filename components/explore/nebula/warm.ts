/**
 * WARM ON INTENT: start the nebula's workers before Explore is on screen. The engine draws in a worker
 * (./render.worker.ts, ./engine.ts) and the sky is painted in another (./fog.worker.ts). Explore's route calls
 * `warmNebula()` from its loader, which the router runs on a link's hover, focus or touch (`defaultPreload: 'intent'`),
 * so both workers' code is fetched and parsed while the page's data loads: by the time the stage mounts, the renderer
 * is waiting for the canvas and the opening starts in the frame the page arrives (./ref.ts takes them). A warm worker
 * nobody mounts is ended after `WARM_IDLE_MS`.
 *
 * The route imports it dynamically at the intent (a top-level import would land in the entry every page loads), and it
 * imports nothing, so that fetch is one small chunk: two `new Worker` calls and their bookkeeping. The workers' code is
 * fetched only when one starts.
 */

/** A started worker and whether its code loaded (it posts `ready`, ./render.worker.ts). */
export interface WarmWorker {
  worker: Worker;
  ready: Promise<boolean>;
}

/** A warm worker nobody mounted is ended this long after it was started. */
const WARM_IDLE_MS = 60_000;

/** Can this browser hand a canvas to a worker? */
function offscreenSupported(): boolean {
  return (
    typeof window !== 'undefined' &&
    typeof Worker !== 'undefined' &&
    typeof OffscreenCanvas !== 'undefined' &&
    typeof HTMLCanvasElement !== 'undefined' &&
    'transferControlToOffscreen' in HTMLCanvasElement.prototype
  );
}

let warmRender: (WarmWorker & { timer: number }) | null = null;
let warmFog: { worker: Worker; timer: number } | null = null;

function startRender(): WarmWorker | null {
  if (!offscreenSupported()) return null;
  try {
    const worker = new Worker(new URL('./render.worker.ts', import.meta.url), { type: 'module', name: 'nebula' });
    const ready = new Promise<boolean>((resolve) => {
      const onMessage = (e: MessageEvent<{ type?: string }>) => {
        if (e.data?.type !== 'ready') return;
        worker.removeEventListener('message', onMessage);
        resolve(true);
      };
      worker.addEventListener('message', onMessage);
      worker.addEventListener('error', () => resolve(false), { once: true });
    });
    return { worker, ready };
  } catch {
    return null;
  }
}

/** The sky's painter (./fog.worker.ts), where a worker can paint (OffscreenCanvas in workers). */
export function startFog(): Worker | null {
  if (typeof Worker === 'undefined' || typeof OffscreenCanvas === 'undefined') return null;
  try {
    return new Worker(new URL('./fog.worker.ts', import.meta.url), { type: 'module', name: 'nebula-fog' });
  } catch {
    return null;
  }
}

/**
 * Start the renderer's and the painter's workers now, if they are not already: a link to Explore was pointed at. Safe
 * to call on the server (it does nothing) and as often as the router likes. Under Still the engine still draws the one
 * picture, so the worker is still the way it is drawn.
 */
export function warmNebula(): void {
  if (typeof window === 'undefined') return;
  if (!warmRender) {
    const render = startRender();
    if (render) {
      const timer = window.setTimeout(() => {
        if (warmRender?.worker === render.worker) {
          render.worker.terminate();
          warmRender = null;
        }
      }, WARM_IDLE_MS);
      warmRender = { ...render, timer };
    }
  }
  if (!warmFog) {
    const worker = startFog();
    if (worker) {
      const timer = window.setTimeout(() => {
        if (warmFog?.worker === worker) {
          worker.terminate();
          warmFog = null;
        }
      }, WARM_IDLE_MS);
      warmFog = { worker, timer };
    }
  }
}

/** The warm renderer, or a new one (a direct visit, or a link followed without intent). Null where none can run. */
export function takeRender(): WarmWorker | null {
  const warm = warmRender;
  warmRender = null;
  if (warm) {
    window.clearTimeout(warm.timer);
    return warm;
  }
  return startRender();
}

/** The warm painter, if there is one (the host starts its own otherwise). */
export function takeFog(): Worker | null {
  const warm = warmFog;
  warmFog = null;
  if (!warm) return null;
  window.clearTimeout(warm.timer);
  return warm.worker;
}
