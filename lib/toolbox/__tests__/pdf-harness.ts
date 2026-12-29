/** Opens PDFs for the PDF editor's tests with pdf.js itself, as the page does, so what is checked is what a reader sees. */
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { getDocument, OPS, type PDFPageProxy } from 'pdfjs-dist/legacy/build/pdf.mjs';
import { linesOf, openDocument, saveDocument, type PageJob } from '@/lib/toolbox/pdf/document';
import { withItem, type EditedPage, type Item, type TextItem } from '@/lib/toolbox/pdf/edits';
import type { TextLine } from '@/lib/toolbox/pdf/lines';
import { readMarks, type LoadedFont } from '@/lib/toolbox/pdf/marks';
import { TrueType } from '@/lib/toolbox/pdf/ttf';
import type { Tools } from '@/lib/toolbox/pdf/write';

const require = createRequire(import.meta.url);
const folder = dirname(require.resolve('pdfjs-dist/package.json'));

export const openPdfjs = (bytes: Uint8Array, password = '') =>
  getDocument({ data: bytes.slice(), password, standardFontDataUrl: `${join(folder, 'standard_fonts')}/`, cMapUrl: `${join(folder, 'cmaps')}/`, cMapPacked: true, verbosity: 0 }).promise;

export async function marksOf(page: PDFPageProxy) {
  const list = await page.getOperatorList({ annotationMode: 0 });
  return readMarks(list, OPS, (name) => (page.commonObjs.has(name) ? (page.commonObjs.get(name) as LoadedFont) : null));
}

const files = { sans: 'arimo/400Regular/Arimo_400Regular', serif: 'tinos/400Regular/Tinos_400Regular', mono: 'cousine/400Regular/Cousine_400Regular' };
/** One transparent pixel. */
export const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
export const loadFont = (family: keyof typeof files) => new TrueType(readFileSync(require.resolve(`@expo-google-fonts/${files[family]}.ttf`)));
export const tools: Tools = {
  font: async (family) => loadFont(family),
  measure: (text) => text.length * 0.5,
  draw: async (text) => ({ png: PIXEL, left: 0, right: text.length * 0.5, top: 1, bottom: 0.3 }),
  picture: () => ({ type: 'png', bytes: PIXEL }),
};

/** A PDF, its first page read, and a way to save it with things on that page. */
export async function openForTest(bytes: Uint8Array, index = 0) {
  const pdfjs = await openPdfjs(bytes);
  const marks = await marksOf(await pdfjs.getPage(index + 1));
  const { lines, faces, content, frame } = linesOf(await openDocument({ bytes }), index, marks);
  const pages = Array.from({ length: pdfjs.numPages }, (_, i): EditedPage => ({ id: `p${i}`, source: 'a', index: i, turn: 0, items: [] }));
  const save = (items: readonly Item[], more: { pages?: readonly EditedPage[]; fields?: Record<string, string | boolean>; clean?: PageJob['clean']; words?: PageJob['words']; onCovered?: (page: number) => void; password?: string; opensFreely?: boolean; allowed?: ReadonlySet<number> } = {}) =>
    saveDocument({
      edits: { pages: (more.pages ?? pages).map((p) => (p.index === index ? items.reduce(withItem, p) : p)), fields: more.fields ?? {} },
      files: new Map([['a', { bytes, password: more.password, opensFreely: more.opensFreely ?? false, allowed: more.allowed ?? null }]]),
      first: 'a',
      page: async (p) => ({ marks: await marksOf(await pdfjs.getPage(p.index + 1)), items: p.items, clean: more.clean ?? (async () => null), words: p.index === index ? (more.words ?? []) : [] }),
      faces: new Map([['a', faces]]),
      tools,
      onCovered: more.onCovered,
    });
  return { lines, faces, content, frame, marks, pages, save, count: pdfjs.numPages };
}

export const replacing = (line: TextLine, text: string): TextItem => ({
  id: 't', kind: 'text', text, x: line.x, y: line.y, angle: line.angle, size: line.size, family: line.family, bold: line.bold, italic: line.italic, color: line.color,
  own: line.name, stretch: line.stretch, tracking: line.tracking, wordGap: line.wordGap, rtl: line.rtl, replaces: { glyphs: line.glyphs, areas: [] },
});

/** The words of a page, as a reader would copy them. */
export async function textOf(bytes: Uint8Array, index = 0, password = ''): Promise<string> {
  const page = await (await openPdfjs(bytes, password)).getPage(index + 1);
  const { items } = await page.getTextContent();
  return items.map((i) => ('str' in i ? i.str + (i.hasEOL ? '\n' : '') : '')).join('');
}
