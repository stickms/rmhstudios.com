/**
 * Explore's web canvas (`ExploreIndex`): `webCanvas(model, mode)` is the ref callback for a `<canvas data-xw-canvas>`
 * inside the map. It is all the component needs, so the hero stays markup without a hook or an effect. The stage that
 * draws (`./stage`, with `./draw`) loads on the first canvas that mounts, off the critical path, and it is also what lets a reader drag the map's nodes with a
 * mouse; the server render and a browser without script keep the SVG web, where the canvas is an empty, transparent
 * box.

 */
import type { ExploreIndexModel } from '@/lib/explore-index';
import { orFallback } from '@/lib/errors/settle';

type Mode = 'hero';
type CanvasRef = (canvas: HTMLCanvasElement | null) => (() => void) | undefined;

type Stage = typeof import('./stage');

let stage: Promise<Stage | undefined> | undefined;

/**
 * The stage, loaded once. A failed load (a stale chunk after a deploy) is reported once and leaves the SVG as the web;
 * it is not kept, so the next canvas to mount tries again.
 */
function loadStage(): Promise<Stage | undefined> {
  stage ??= orFallback(import('./stage'), undefined, { source: 'explore-web-stage' }).then((s) => {
    if (!s) stage = undefined;
    return s;
  });
  return stage;
}

/** One callback per model and mode, so a re-render hands React the same ref and the canvas is not re-registered. */
const refs = new WeakMap<ExploreIndexModel, Partial<Record<Mode, CanvasRef>>>();

export function webCanvas(model: ExploreIndexModel, mode: Mode): CanvasRef {
  const byMode = refs.get(model) ?? {};
  refs.set(model, byMode);
  return (byMode[mode] ??= (canvas) => {
    if (!canvas) return undefined;
    let release: (() => void) | undefined;
    let gone = false;
    const load = () => {
      void loadStage().then((s) => {
        if (s && !gone && !release) release = s.register(canvas, model, mode);
      });
    };
    load();
    return () => {
      gone = true;
      release?.();
    };
  });
}
