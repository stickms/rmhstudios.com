/**
 * pdf.js, loaded only when a PDF is opened (the RMH Research reader, image to text): the library and its worker are a
 * dynamic import, so no other page pays for them (`scripts/check-entry-composition.ts` keeps it that way). The worker is
 * a same-origin file (the CSP allows `worker-src 'self'`), and the font, colour-profile and image-decoder data come from
 * `public/vendor/pdfjs/`, recorded in its README.
 */
import type * as PdfjsLib from 'pdfjs-dist';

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

/** Where the document comes from: a file on the server, or one from this device. */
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
