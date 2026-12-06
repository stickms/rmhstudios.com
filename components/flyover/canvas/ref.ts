/**
 * The flyover's canvases (docs/flyover.md "Canvas"): a ref callback a component puts on a `<canvas data-fly-canvas>`.
 * It is all a component needs, so markup-only components (`SpineStation`, `SiteShell`) gain a canvas without a hook.
 * The stage that draws (`./stage`) loads on the first canvas that mounts, off the critical path; the server render and
 * a browser without script keep the plain page, where the canvas is an empty, transparent box.
 */
import { orFallback } from '@/lib/errors/settle';

type Kind = 'gate' | 'sky';
type Stage = typeof import('./stage');

let stage: Promise<Stage | undefined> | undefined;

/**
 * The stage, loaded once. A failed load (a stale chunk after a deploy) is reported and leaves the plain page; it is not
 * kept, so the next canvas to mount tries again.
 */
function loadStage(): Promise<Stage | undefined> {
  stage ??= orFallback(import('./stage'), undefined, { source: 'flyover-canvas-stage' }).then((s) => {
    if (!s) stage = undefined;
    return s;
  });
  return stage;
}

export function flyCanvas(canvas: HTMLCanvasElement | null): (() => void) | undefined {
  if (!canvas) return undefined;
  const kind = canvas.dataset.flyCanvas as Kind | undefined;
  if (kind !== 'gate' && kind !== 'sky') return undefined;
  let release: (() => void) | undefined;
  let gone = false;
  void loadStage().then((s) => {
    if (s && !gone) release = s.register(canvas, kind);
  });
  return () => {
    gone = true;
    release?.();
  };
}
