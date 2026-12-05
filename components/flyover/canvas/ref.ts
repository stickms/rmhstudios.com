/**
 * The flyover's canvases (docs/flyover.md "Canvas"): a ref callback a component puts on a `<canvas data-fly-canvas>`.
 * It is all a component needs, so markup-only components (`SpineStation`, `ExploreIndex`) gain a canvas without a hook.
 * The stage that draws (`./stage`) loads on the first canvas that mounts, off the critical path; the server render and
 * a browser without script keep the plain page, where the canvas is an empty, transparent box.
 */
type Kind = 'gate' | 'dust' | 'sky';

let stage: Promise<typeof import('./stage')> | undefined;

export function flyCanvas(canvas: HTMLCanvasElement | null): (() => void) | undefined {
  if (!canvas) return undefined;
  const kind = canvas.dataset.flyCanvas as Kind | undefined;
  if (kind !== 'gate' && kind !== 'dust' && kind !== 'sky') return undefined;
  let release: (() => void) | undefined;
  let gone = false;
  stage ??= import('./stage');
  void stage.then((s) => {
    if (!gone) release = s.register(canvas, kind);
  });
  return () => {
    gone = true;
    release?.();
  };
}
