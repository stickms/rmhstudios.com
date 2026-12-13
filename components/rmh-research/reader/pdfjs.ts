/**
 * pdf.js for the reader, loaded only when a reader opens: the library and its worker are a dynamic import, so no
 * other page pays for them (`scripts/check-entry-composition.ts` keeps it that way). The worker is a same-origin
 * file (the CSP allows `worker-src 'self'`), and the font, colour-profile and image-decoder data come from
 * `public/vendor/pdfjs/`, recorded in its README.
 */
import type * as PdfjsLib from 'pdfjs-dist';
import { orFallback } from '@/lib/errors/settle';

export type Pdfjs = typeof PdfjsLib;
export type PdfDocument = PdfjsLib.PDFDocumentProxy;
export type PdfPage = PdfjsLib.PDFPageProxy;
export type PdfLoadingTask = PdfjsLib.PDFDocumentLoadingTask;

let loading: Promise<Pdfjs> | null = null;

export function loadPdfjs(): Promise<Pdfjs> {
  loading ??= (async () => {
    const pdfjs = await import('pdfjs-dist');
    const workerUrl = (await import('pdfjs-dist/build/pdf.worker.min.mjs?url')).default;
    pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
    return pdfjs;
  })();
  // A failed chunk load should be retried on the next open, not remembered.
  loading.catch(() => {
    loading = null;
  });
  return loading;
}

/** Where the document comes from: the server's copy of an open-access paper, or a file the reader opened. */
export type PdfSource = { kind: 'url'; url: string } | { kind: 'file'; data: Uint8Array };

export function openPdf(pdfjs: Pdfjs, source: PdfSource): PdfLoadingTask {
  const shared = {
    cMapUrl: '/vendor/pdfjs/cmaps/',
    cMapPacked: true,
    standardFontDataUrl: '/vendor/pdfjs/standard_fonts/',
    wasmUrl: '/vendor/pdfjs/wasm/',
    iccUrl: '/vendor/pdfjs/iccs/',
    // Scripts inside a PDF never run here.
    enableScripting: false,
    isEvalSupported: false,
  };
  if (source.kind === 'file') return pdfjs.getDocument({ ...shared, data: source.data });
  // Range requests: the first page shows after a few hundred kilobytes, not the whole file.
  return pdfjs.getDocument({ ...shared, url: source.url, disableAutoFetch: true, disableStream: false, rangeChunkSize: 262144 });
}

/** A heading in the document's own outline, flattened, with the page it points at (1-based). */
export interface OutlineEntry {
  title: string;
  page: number;
  depth: number;
}

interface OutlineNode {
  title: string;
  dest: string | unknown[] | null;
  items?: OutlineNode[];
}
type RawOutline = OutlineNode[];

export async function readOutline(doc: PdfDocument, max = 200): Promise<OutlineEntry[]> {
  // A PDF whose outline cannot be read still opens; the failure is reported, the contents list is just empty.
  const raw = ((await orFallback(doc.getOutline(), null, { source: 'rmh-research:pdf-outline' })) ?? []) as RawOutline;
  const out: OutlineEntry[] = [];
  const walk = async (items: RawOutline, depth: number) => {
    for (const item of items) {
      if (out.length >= max) return;
      const page = await destPage(doc, item.dest);
      if (page) out.push({ title: item.title.trim(), page, depth });
      if (item.items?.length && depth < 2) await walk(item.items, depth + 1);
    }
  };
  await walk(raw, 0);
  return out;
}

async function destPage(doc: PdfDocument, dest: string | unknown[] | null): Promise<number | null> {
  try {
    const explicit = typeof dest === 'string' ? await doc.getDestination(dest) : dest;
    if (!Array.isArray(explicit) || explicit.length === 0) return null;
    const ref = explicit[0];
    if (typeof ref === 'number') return ref + 1;
    if (ref && typeof ref === 'object') return (await doc.getPageIndex(ref as Parameters<PdfDocument['getPageIndex']>[0])) + 1;
    return null;
  } catch {
    return null;
  }
}

/**
 * Folds one character for find: lower case, accents dropped, one character in and one out, so an offset into the
 * folded text is the same offset into the page's own text and a match can be painted where it sits.
 */
export function foldChar(c: string): string {
  const lower = c.toLowerCase();
  if (lower.length !== 1) return c;
  const bare = lower.normalize('NFD').replace(/\p{M}+/gu, '');
  return bare.length === 1 ? bare : lower;
}

/** Folds a string one UTF-16 unit at a time (DOM offsets count units), so the result is exactly as long. */
export function foldText(s: string): string {
  let out = '';
  for (let i = 0; i < s.length; i++) out += foldChar(s.charAt(i));
  return out;
}
