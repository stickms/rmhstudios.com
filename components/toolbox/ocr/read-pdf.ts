import { loadPdfjs, openPdf, type PdfDocument, type PdfPage } from '@/lib/library/pdfjs';
import { PDF_SCALE, readingSize } from '@/lib/toolbox/ocr';
import type { Pixels } from '@/lib/toolbox/ocr-engine';
import { OcrError, type Pages } from './read-picture';

/** Page `n`, drawn on white, at up to 200 dpi. Null when the page is damaged. */
async function draw(doc: PdfDocument, n: number, signal: AbortSignal): Promise<HTMLCanvasElement | null> {
  let page: PdfPage;
  try {
    page = await doc.getPage(n);
  } catch {
    return null;
  }
  const own = page.getViewport({ scale: 1 });
  const { width, height } = readingSize({ width: own.width * PDF_SCALE, height: own.height * PDF_SCALE });
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  if (!canvas.getContext('2d', { willReadFrequently: true })) throw new OcrError('memory');
  const task = page.render({ canvas, viewport: page.getViewport({ scale: width / own.width }), background: '#fff' });
  const cancel = () => task.cancel();
  signal.addEventListener('abort', cancel);
  try {
    await task.promise;
    return canvas;
  } catch {
    if (signal.aborted) throw new OcrError('cancelled');
    return null;
  } finally {
    signal.removeEventListener('abort', cancel);
    page.cleanup();
  }
}

const THUMB_WIDTH = 240;

function thumbnail(canvas: HTMLCanvasElement): Promise<Blob | null> {
  const small = document.createElement('canvas');
  small.width = THUMB_WIDTH;
  small.height = Math.max(1, Math.round((canvas.height * THUMB_WIDTH) / canvas.width));
  const ctx = small.getContext('2d');
  if (!ctx) return Promise.resolve(null);
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(canvas, 0, 0, small.width, small.height);
  return new Promise((resolve) => small.toBlob(resolve, 'image/jpeg', 0.85));
}

/** The pages of a PDF, drawn by pdf.js when each is asked for. */
export async function openPdfPages(file: File): Promise<Pages> {
  const pdfjs = await loadPdfjs().catch((e: unknown) => {
    throw new OcrError('connection', String(e));
  });
  const task = openPdf(pdfjs, { kind: 'file', data: new Uint8Array(await file.arrayBuffer()) });
  let doc;
  try {
    doc = await task.promise;
  } catch (e) {
    await task.destroy();
    throw new OcrError(e instanceof Error && e.name === 'PasswordException' ? 'locked' : 'unreadable', String(e));
  }
  let preview: Blob | null = null;
  return {
    count: doc.numPages,
    preview: () => preview,
    pixels: async (n, signal): Promise<Pixels | null> => {
      const canvas = await draw(doc, n, signal);
      if (!canvas) return null;
      if (n === 1) preview = await thumbnail(canvas);
      const { width, height } = canvas;
      const { data } = canvas.getContext('2d')!.getImageData(0, 0, width, height);
      // Safari keeps a canvas's memory until it is collected, unless it is emptied.
      canvas.width = 0;
      return { width, height, data };
    },
    close: () => void task.destroy(),
  };
}
