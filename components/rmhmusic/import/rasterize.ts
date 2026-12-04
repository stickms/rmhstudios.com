/**
 * Turning a picked file into page strips, in the browser only. An image is one page; a PDF is rendered page by page
 * with pdf.js (same worker setup as the library reader). Each page is drawn at a fixed width, cut into strips in
 * the blank gaps between systems (`cutStrips`) and encoded as JPEG data URLs. Nothing is uploaded or stored here: the
 * strips live in memory until the member sends a page to be read.
 */
import { MAX_STRIP_CHARS } from '@/lib/rmhmusic/import/import-schema';
import { cutStrips } from '@/lib/rmhmusic/import/strips';

const PAGE_WIDTH = 1600;
export const MAX_FILE_BYTES = 25 * 1024 * 1024;
export const MAX_PDF_PAGES = 40;

export interface PageImage {
  /** The strips to send, top to bottom. */
  strips: string[];
  /** The whole page, small, to show beside the result. */
  preview: string;
}

export interface Source {
  count: number;
  page: (index: number) => Promise<PageImage>;
  close: () => void;
}

export class ImportFileError extends Error {}

/** The few pdf.js members used here, so the dynamic import needs no loose typing. */
interface PdfPage {
  getViewport: (o: { scale: number }) => { width: number; height: number };
  render: (o: { canvasContext: CanvasRenderingContext2D; viewport: { width: number; height: number } }) => {
    promise: Promise<void>;
  };
}
interface PdfDoc {
  numPages: number;
  getPage: (n: number) => Promise<PdfPage>;
  destroy?: () => unknown;
}

async function loadPdfjs() {
  const pdfjs = await import('pdfjs-dist');
  pdfjs.GlobalWorkerOptions.workerSrc = (await import('pdfjs-dist/build/pdf.worker.min.mjs?url')).default;
  return pdfjs;
}

function newCanvas(w: number, h: number): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = Math.max(1, Math.round(w));
  c.height = Math.max(1, Math.round(h));
  return c;
}

/** Dark pixels per row (luminance under 140), for finding the blank gaps. */
function inkProfile(canvas: HTMLCanvasElement): number[] {
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  const { data, width, height } = ctx.getImageData(0, 0, canvas.width, canvas.height);
  const ink: number[] = new Array<number>(height).fill(0);
  for (let y = 0; y < height; y++) {
    let n = 0;
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      if (data[i]! * 0.299 + data[i + 1]! * 0.587 + data[i + 2]! * 0.114 < 140) n++;
    }
    ink[y] = n;
  }
  return ink;
}

function encode(canvas: HTMLCanvasElement): string {
  for (const q of [0.85, 0.7, 0.55]) {
    const url = canvas.toDataURL('image/jpeg', q);
    if (url.length <= MAX_STRIP_CHARS) return url;
  }
  throw new ImportFileError('A strip of this page is too large to send.');
}

/** A page canvas (white background, at `PAGE_WIDTH`) to strips and a preview. */
function toPage(canvas: HTMLCanvasElement): PageImage {
  const strips = cutStrips(inkProfile(canvas), canvas.width).map((r) => {
    const part = newCanvas(canvas.width, r.y1 - r.y0);
    part.getContext('2d')!.drawImage(canvas, 0, r.y0, canvas.width, r.y1 - r.y0, 0, 0, canvas.width, r.y1 - r.y0);
    return encode(part);
  });
  const small = newCanvas(800, (canvas.height * 800) / canvas.width);
  small.getContext('2d')!.drawImage(canvas, 0, 0, small.width, small.height);
  return { strips, preview: small.toDataURL('image/jpeg', 0.7) };
}

export async function openSource(file: File): Promise<Source> {
  if (file.size > MAX_FILE_BYTES) throw new ImportFileError('That file is over 25 MB.');
  const isPdf = file.type === 'application/pdf' || file.name.toLowerCase().endsWith('.pdf');
  if (!isPdf) {
    if (!/^image\/(png|jpeg|webp)$/.test(file.type)) throw new ImportFileError('Choose a PDF, PNG, JPEG or WebP file.');
    const bitmap = await createImageBitmap(file);
    return {
      count: 1,
      page: async () => {
        const c = newCanvas(PAGE_WIDTH, (bitmap.height * PAGE_WIDTH) / bitmap.width);
        const ctx = c.getContext('2d')!;
        ctx.fillStyle = '#fff';
        ctx.fillRect(0, 0, c.width, c.height);
        ctx.drawImage(bitmap, 0, 0, c.width, c.height);
        return toPage(c);
      },
      close: () => bitmap.close(),
    };
  }
  const pdfjs = await loadPdfjs();
  const doc = (await pdfjs.getDocument({ data: new Uint8Array(await file.arrayBuffer()) })
    .promise) as unknown as PdfDoc;
  return {
    count: Math.min(doc.numPages, MAX_PDF_PAGES),
    page: async (index: number) => {
      const page = await doc.getPage(index + 1);
      const scale = PAGE_WIDTH / page.getViewport({ scale: 1 }).width;
      const viewport = page.getViewport({ scale });
      const c = newCanvas(viewport.width, viewport.height);
      const ctx = c.getContext('2d')!;
      ctx.fillStyle = '#fff';
      ctx.fillRect(0, 0, c.width, c.height);
      await page.render({ canvasContext: ctx, viewport }).promise;
      return toPage(c);
    },
    close: () => void doc.destroy?.(),
  };
}
