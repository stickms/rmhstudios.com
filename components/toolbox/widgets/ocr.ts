/**
 * The readers for the picture-to-text page Rust draws (web-rs/crates/ui/src/browser/toolbox/ocr.rs): the files are
 * opened and drawn as React's tool does it, and each page's lines are read by the same worker, off the main thread
 * (PaddleOCR on onnxruntime, Tesseract for Arabic). Putting the lines in order and the text together is Rust.
 */
import { OcrError, closeReader, openPages, readPage, type Pages } from '@/components/toolbox/ocr/read-picture';
import { reportClientError } from '@/lib/client-errors';
import type { OcrModel } from '@/lib/toolbox/ocr';
import type { Pixels } from '@/lib/toolbox/ocr-engine';
import { register } from './register';

let next = 1;
const files = new Map<number, Pages>();
let stopping: AbortController | null = null;

/** The longer side of the page shown beside its text. */
const VIEW_SIDE = 1400;

/** The page as a picture to show: the reader takes the pixels away. */
function viewOf({ width, height, data }: Pixels): Promise<Blob | null> {
  const full = document.createElement('canvas');
  full.width = width;
  full.height = height;
  full.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(data), width, height), 0, 0);
  const k = Math.min(1, VIEW_SIDE / Math.max(width, height));
  const small = document.createElement('canvas');
  small.width = Math.max(1, Math.round(width * k));
  small.height = Math.max(1, Math.round(height * k));
  small.getContext('2d')?.drawImage(full, 0, 0, small.width, small.height);
  full.width = 0;
  return new Promise((resolve) => small.toBlob(resolve, 'image/jpeg', 0.85));
}

function failed(e: unknown) {
  const reason = e instanceof OcrError ? e.reason : 'start';
  if (reason === 'start' || reason === 'memory') reportClientError(e, { source: 'toolbox:ocr' });
  return { failed: reason };
}

register('ocr', {
  async open(file: File) {
    try {
      const pages = await openPages(file);
      const id = next++;
      files.set(id, pages);
      return { id, count: pages.count };
    } catch (e) {
      return failed(e);
    }
  },
  /** Page `n` of the file `id`. `{ blank }` for one that could not be drawn. */
  async read(id: number, n: number, model: OcrModel, onStage: (downloaded: number, progress: number) => void) {
    const stop = new AbortController();
    stopping = stop;
    try {
      const pages = files.get(id)!;
      const pixels = await pages.pixels(n, stop.signal);
      if (stop.signal.aborted) throw new OcrError('cancelled');
      if (!pixels) return { blank: true };
      const { width, height } = pixels;
      const view = await viewOf(pixels);
      const page = await readPage(
        pixels,
        model,
        (stage) => ('downloaded' in stage ? onStage(stage.downloaded, -1) : onStage(-1, stage.progress)),
        stop.signal,
      );
      return { lines: page.lines, confidence: page.confidence, width, height, view };
    } catch (e) {
      return failed(e);
    }
  },
  preview: (id: number) => files.get(id)?.preview() ?? null,
  stop: () => stopping?.abort(),
  close(id: number) {
    files.get(id)?.close();
    files.delete(id);
  },
  /** The page is going: the reader's memory is let go. */
  release: () => closeReader(),
});
