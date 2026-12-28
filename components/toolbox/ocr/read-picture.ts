import { FfmpegError } from '../convert/ffmpeg-engine';
import { decodePicture, type Picture } from '../convert/canvas-engine';
import { readingSize, type OcrModel } from '@/lib/toolbox/ocr';
import type { OcrResult, Pixels } from '@/lib/toolbox/ocr-engine';
import type { FromReader, ToReader } from './ocr.worker';

export type OcrFailure =
  /** The browser could not open the picture. */
  | 'unreadable'
  | 'connection'
  /** The page is older than the site's current build, whose files have other names. */
  | 'outdated'
  | 'memory'
  | 'start';

export class OcrError extends Error {
  constructor(
    readonly reason: OcrFailure | 'cancelled',
    detail = '',
  ) {
    super(detail ? `${reason}: ${detail}` : reason);
  }
}

export type OcrStage = { downloaded: number } | { progress: number };

/** Kept between pictures, with the models it has loaded. */
let worker: Worker | null = null;

/** Lets go of the reader and the memory it holds, stopping whatever it was reading. */
export function closeReader(): void {
  worker?.terminate();
  worker = null;
}

async function pixelsOf(file: File): Promise<Pixels> {
  let picture: Picture;
  try {
    picture = await decodePicture(file);
  } catch (e) {
    if (e instanceof FfmpegError && e.reason === 'load-failed') throw new OcrError('connection', e.message);
    if (e instanceof FfmpegError && e.reason === 'outdated') throw new OcrError('outdated');
    throw new OcrError('unreadable', String(e));
  }
  const { width, height } = readingSize(picture.size);
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new OcrError('memory');
  // Text on a transparent picture is read as if on paper.
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, width, height);
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(picture.source, 0, 0, width, height);
  if ('close' in picture.source) picture.source.close();
  return { width, height, data: ctx.getImageData(0, 0, width, height).data };
}

/** The text in `file`. One picture at a time: a second call must wait for the first. */
export async function readPicture(file: File, model: OcrModel, onStage: (stage: OcrStage) => void, signal: AbortSignal): Promise<OcrResult> {
  const pixels = await pixelsOf(file);
  if (signal.aborted) throw new OcrError('cancelled');
  worker ??= new Worker(new URL('./ocr.worker.ts', import.meta.url), { type: 'module', name: 'ocr' });
  const running = worker;
  return new Promise<OcrResult>((resolve, reject) => {
    // A failed or stopped reader may be left half way through, so the next picture starts a fresh one.
    const fail = (error: OcrError) => {
      signal.removeEventListener('abort', cancel);
      closeReader();
      reject(error);
    };
    const cancel = () => fail(new OcrError('cancelled'));
    signal.addEventListener('abort', cancel);
    running.onmessage = ({ data }: MessageEvent<FromReader>) => {
      if ('failed' in data) fail(new OcrError(data.failed === 'missing' ? 'outdated' : data.failed, data.detail));
      else if ('text' in data) {
        signal.removeEventListener('abort', cancel);
        resolve(data);
      } else onStage(data);
    };
    running.onerror = (e) => fail(new OcrError('start', e.message));
    running.postMessage({ pixels, model } satisfies ToReader, [pixels.data.buffer as ArrayBuffer]);
  });
}
