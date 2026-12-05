/**
 * Start the reader's slow dependencies while its own chunk is still downloading.
 *
 * The route's lazy reader chunk and pdf.js load one after the other, and the file's first bytes only start moving
 * once pdf.js asks for them. This begins all three at once: the pdf.js module and worker (cached by the module system
 * for the reader's own `import()` a moment later), and a two-byte ranged read of the book, which makes the server
 * learn the file's layout (and inflate a gzipped book into its cache) before the first real range arrives. Client
 * only, best effort, and nothing waits on it.
 */
import type { LibraryBook } from '@/lib/library/library';

export function warmReader(book: Pick<LibraryBook, 'format' | 'url'>): void {
  if (book.format === 'epub') return;
  void import('pdfjs-dist').catch(() => {});
  void import('pdfjs-dist/build/pdf.worker.min.mjs?url').catch(() => {});
  void fetch(book.url, { headers: { Range: 'bytes=0-1' } }).catch(() => {});
}
