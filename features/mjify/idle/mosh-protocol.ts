/** The messages between the page and the datamosh's worker (./mosh.worker.ts, ./overlay.ts). */
import type { Point, StillRect } from './mosh-core';

export type MoshIn =
  /** The canvas the mosh draws to, handed over while the takeover prepares, so the shaders compile then. */
  | {
      type: 'init';
      canvas: OffscreenCanvas;
      side: number;
      sizeCss: number;
      blocks: number;
      blockCss: number;
      gain: number;
    }
  /** The first scroll: the takeover's picture (`side` pixels a side) and the page under it, at scroll `base`. */
  | { type: 'begin'; frame: ImageBitmap; capture: ImageBitmap; still: StillRect[]; base: Point }
  /** The document's scroll, as each scroll event reads it. */
  | { type: 'scroll'; at: Point }
  /** The page captured again at scroll `at`, at the capture's size: the worker scales it. */
  | { type: 'recapture'; capture: ImageBitmap; still: StillRect[]; at: Point }
  | { type: 'dispose' };

export type MoshOut =
  /** The worker's code loaded. */
  | { type: 'ready' }
  /** Whether the renderer was made (WebGL2 in a worker, the shaders compiled). */
  | { type: 'init'; ok: boolean }
  /** Whether the first frame is drawn: the page may put the mosh's canvas in front now, or must return. */
  | { type: 'begun'; ok: boolean }
  /** Every block shows the page, or the GPU is gone: the takeover is over. */
  | { type: 'spent' };
