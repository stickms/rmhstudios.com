/**
 * A canvas whose pixels cannot be read between frames (WebGL without a preserved drawing buffer) registers how to
 * draw itself again, so a reader can ask for a frame and read it in the same task.
 */

const redraws = new WeakMap<HTMLCanvasElement, () => void>();

/** Returns a release function that removes the registration only if it is still the registered one. */
export function registerCanvasRedraw(canvas: HTMLCanvasElement, redraw: () => void): () => void {
  redraws.set(canvas, redraw);
  return () => {
    if (redraws.get(canvas) === redraw) redraws.delete(canvas);
  };
}

export function redrawCanvasNow(canvas: HTMLCanvasElement): void {
  redraws.get(canvas)?.();
}
