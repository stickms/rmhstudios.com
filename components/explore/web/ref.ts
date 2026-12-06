/**
 * Explore's web canvas (`ExploreIndex`): `webCanvas(model, mode)` is the ref callback for a `<canvas data-xw-canvas>`
 * inside the map. It is all the component needs, so the hero stays markup without a hook or an effect. The stage that
 * draws (`./stage`, with `./draw`) loads on the first canvas that mounts, off the critical path, as the flyover's
 * canvases do (`components/flyover/canvas/ref.ts`); the server render and a browser without script keep the SVG web,
 * where the canvas is an empty, transparent box.
 *
 * The sections' canvas (`ExploreSections`) zooms only on a wide window with motion on and not on iOS (`ZOOM_MEDIA`), so
 * a phone, iOS or a reader who asked for less motion never loads the stage for it: the sections keep their still
 * drawings. A window that later widens loads it then.
 */
import type { ExploreIndexModel } from '@/lib/explore-index';
import { orFallback } from '@/lib/errors/settle';

type Mode = 'hero' | 'sections';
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

/** Where the sections' camera may move: a wide window, motion on. iOS and Globe motion Still are checked beside it. */
export const ZOOM_MEDIA = '(min-width: 1024px) and (prefers-reduced-motion: no-preference)';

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
    if (mode === 'hero') load();
    else if (!document.documentElement.classList.contains('ios-webkit')) {
      const zoom = matchMedia(ZOOM_MEDIA);
      const onChange = () => {
        if (!zoom.matches) return;
        zoom.removeEventListener('change', onChange);
        load();
      };
      zoom.addEventListener('change', onChange);
      onChange();
      return () => {
        gone = true;
        zoom.removeEventListener('change', onChange);
        release?.();
      };
    }
    return () => {
      gone = true;
      release?.();
    };
  });
}
