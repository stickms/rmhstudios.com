/**
 * The canvases the datamosh draws through, on the page or in its worker (spec 8.4). A worker has no document, so a
 * scratch canvas is an OffscreenCanvas wherever the browser has one, and a page canvas only where it does not (where
 * there is no worker either).
 */

export type MoshCanvas = HTMLCanvasElement | OffscreenCanvas;
/** A picture the mosh is handed: a canvas on the page, a bitmap in the worker. */
export type MoshSource = HTMLCanvasElement | OffscreenCanvas | ImageBitmap;
export type Context2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

export function scratchCanvas(): MoshCanvas {
  if (typeof OffscreenCanvas === 'function') return new OffscreenCanvas(1, 1);
  return document.createElement('canvas');
}

export function context2d(canvas: MoshCanvas, willReadFrequently: boolean): Context2D | null {
  // The two canvases' overloads do not merge; the options are the same for both.
  return (canvas as OffscreenCanvas).getContext('2d', { willReadFrequently }) as Context2D | null;
}

/** Safari keeps a canvas's backing store until it is collected, and iOS caps the total: a zero size frees it now. */
export function releaseCanvas(canvas: MoshCanvas): void {
  canvas.width = 0;
  canvas.height = 0;
}

export function isBitmap(source: MoshSource): source is ImageBitmap {
  return typeof ImageBitmap === 'function' && source instanceof ImageBitmap;
}
