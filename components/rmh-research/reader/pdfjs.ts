/** The reader's own helpers over pdf.js, which `lib/library/pdfjs.ts` loads. */
import { orFallback } from '@/lib/errors/settle';
import type { PdfDocument } from '@/lib/library/pdfjs';

export { loadPdfjs, openPdf, type PdfDocument, type PdfLoadingTask, type PdfPage, type PdfSource, type Pdfjs } from '@/lib/library/pdfjs';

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

/** Find's folding lives with the passages engine, which anchors quotes the same way; the reader keeps its own helpers. */
export { foldChar, foldText } from '@/lib/rmh-research/passages/anchor';
