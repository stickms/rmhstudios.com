/**
 * The nebula's canvas (`ExploreNebula`): `nebulaCanvas(model)` is the ref callback for its `<canvas>`, and
 * `collapseNebula()` plays the black hole on the stage that is up, for the page to await before it leaves. The engine
 * draws in a worker (./engine.ts), started ahead of time on a link's intent (./warm.ts) or here at mount. Until the
 * engine has drawn, and always without script, the stage is its CSS gradient with the links at their seats.
 */
import type { ExploreIndexModel } from '@/lib/explore-index';
import { NebulaHost } from './host';
import { takeFog, takeRender } from './warm';

type CanvasRef = (canvas: HTMLCanvasElement | null) => (() => void) | undefined;

/** The stage on screen now. */
let live: NebulaHost | null = null;

/**
 * A canvas's host, and its pending teardown. A canvas given to a worker cannot be given again, so a ref that is
 * detached and attached again in the same moment (React's development double-invoke) keeps the host it had.
 */
const mounted = new WeakMap<HTMLCanvasElement, { host: NebulaHost; teardown: number }>();

const refs = new WeakMap<ExploreIndexModel, CanvasRef>();

export function nebulaCanvas(model: ExploreIndexModel): CanvasRef {
  let ref = refs.get(model);
  if (ref) return ref;
  ref = (canvas) => {
    if (!canvas) return undefined;
    const stage = canvas.closest<HTMLElement>('[data-xn]');
    if (!stage) return undefined;
    let entry = mounted.get(canvas);
    if (entry) {
      window.clearTimeout(entry.teardown);
      entry.teardown = 0;
    } else {
      const host = new NebulaHost(canvas, stage, model, takeRender(), takeFog);
      entry = { host, teardown: 0 };
      mounted.set(canvas, entry);
      // The opening plays from the first frame the page is painted in: the engine is off this thread, so it does not
      // wait for the navigation to settle.
      host.open();
    }
    const current = entry;
    live = current.host;
    return () => {
      current.teardown = window.setTimeout(() => {
        mounted.delete(canvas);
        if (live === current.host) live = null;
        current.host.destroy();
      }, 0);
    };
  };
  refs.set(model, ref);
  return ref;
}

/** Resolves when the opening of the stage that is up has finished, or the reader heads past it (at once with none). */
export function nebulaAtRest(): Promise<void> {
  return live ? live.rested : Promise.resolve();
}

/** Play the black hole on the stage that is up, on the way to `to`, resolving when it has closed (at once with none). */
export function collapseNebula(to: string): Promise<void> {
  return live ? live.collapse(to) : Promise.resolve();
}
