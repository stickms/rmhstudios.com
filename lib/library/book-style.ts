/**
 * RMH Studios — Library, the reader's look written into an EPUB's own pages (client-only).
 *
 * One stylesheet goes into every section before it is laid out, both where the pages are counted (`epub-layout.ts`) and
 * where they are drawn (`epub-raster.ts`), so the two agree. It is text inside XML and inside HTML, so it holds no
 * `<`, `>` or `&`.
 *
 * Text size is not here: the page is laid out smaller and drawn larger, which scales type set in pixels too.
 */

import { relativeLuminance } from '@/lib/appearance/contrast';
import type { TextFontId } from '@/lib/appearance/fonts';
import type { Line, PaperColors } from './reader-look';

export interface BookLook extends PaperColors {
  /** Leave the colours the book sets. On a white page they read as the book meant them. */
  bookColors: boolean;
  font: TextFontId | 'book';
  size: number;
  line: Line;
}

const XHTML = 'http://www.w3.org/1999/xhtml';
/** Marks the sheet with the reader's face, for the picture of the page, which has to carry its fonts inside it. */
export const FACES = 'data-reader-faces';
const LOOK = 'data-reader-look';
/** Both sheets, for whoever reads a section's text and must not read these. */
export const READER_SHEETS = `style[${FACES}], style[${LOOK}]`;

/**
 * Everything a book may set text in, except code, formulas and drawings, whose own faces carry meaning. `body` stands
 * before each because the page is drawn as part of an SVG (`epub-snapshot.ts`), so all of it is inside an `svg`.
 */
const SET = ['pre', 'code', 'kbd', 'samp', 'tt', 'math', 'svg']
  .map((tag) => `:not(${tag}):not(body ${tag} *)`)
  .join('');

/** What in a look moves where lines break. */
export const layoutPart = ({ font, size, line }: BookLook): string => `${font}/${size}/${line}`;

export function bookCss(look: BookLook, family?: string): string {
  const { page, text, bookColors, line } = look;
  const rules = [`html, body { background: ${page} !important; color: ${text} !important; }`];
  if (!bookColors) {
    rules.push(
      `body *:not(svg):not(body svg *) { color: ${text} !important; -webkit-text-fill-color: ${text} !important; background-color: transparent !important; }`,
      // Without its colour a link needs the line.
      `a[href] { text-decoration: underline !important; }`,
    );
  }
  // A drawing in black on nothing would vanish into a dark page.
  if (relativeLuminance(page) < 0.2)
    rules.push(`img, body svg:not(:has(image)) { background-color: #f4f1ea !important; }`);
  if (family) rules.push(`body, body *${SET} { font-family: ${family} !important; }`);
  if (line) rules.push(`body, body :is(p, li, dd, dt, blockquote, div, span) { line-height: ${line} !important; }`);
  return rules.join('\n');
}

export interface BookStyle {
  css: string;
  faces: string;
}

const faces = new Map<TextFontId, Promise<{ css: string; family: string }>>();

/** The face's own stylesheet with full addresses, as a section has none to resolve them against. */
function loadFace(id: TextFontId): Promise<{ css: string; family: string }> {
  let face = faces.get(id);
  if (!face) {
    face = (async () => {
      const [{ FONT_ASSETS }, { fontEntry }] = await Promise.all([
        import('@/lib/appearance/font-assets.gen'),
        import('@/lib/appearance/fonts'),
      ]);
      const entry = fontEntry(id)!;
      const sheet = new URL(FONT_ASSETS[id].sheet, location.href).href;
      // The dev server answers a plain fetch of a stylesheet with a script.
      const res = await fetch(sheet, { headers: { accept: 'text/css' } });
      if (!res.ok) throw new Error(`font ${id}: ${res.status}`);
      const rules = (await res.text()).match(/@font-face\s*\{[^}]*\}/g) ?? [];
      const css = rules
        .map((rule) => rule.replace(/url\((['"]?)([^'")]+)\1\)/g, (_, _q, url) => `url('${new URL(url, sheet).href}')`))
        .join('\n');
      const generic = entry.kind === 'serif' ? 'serif' : 'sans-serif';
      return { css, family: `'${entry.family}', ${generic}` };
    })();
    faces.set(id, face);
    face.catch(() => faces.delete(id));
  }
  return face;
}

export async function bookStyle(look: BookLook): Promise<BookStyle> {
  const face = look.font === 'book' ? null : await loadFace(look.font);
  return { css: bookCss(look, face?.family), faces: face?.css ?? '' };
}

/** Write the style into a section that has been read and not yet laid out. */
export function styleSection(doc: Document, style: BookStyle): void {
  const head = doc.querySelector('head') ?? doc.documentElement;
  const add = (css: string, mark: string) => {
    if (!css) return;
    const el = doc.createElementNS(XHTML, 'style');
    el.setAttribute(mark, '');
    el.textContent = css;
    head.append(el);
  };
  add(style.faces, FACES);
  add(style.css, LOOK);
}

/** Of a sheet of `@font-face` rules, the ones that hold a letter of `text`. Each is one script of the face. */
export function facesFor(css: string, text: string, italic: boolean): string {
  const letters = [...new Set(text)].map((c) => c.codePointAt(0)!);
  return (css.match(/@font-face\s*\{[^}]*\}/g) ?? [])
    .filter((rule) => italic || !/font-style:\s*(italic|oblique)/.test(rule))
    .filter((rule) => {
      const ranges = /unicode-range:\s*([^;}]+)/.exec(rule)?.[1];
      if (!ranges) return true;
      return ranges.split(',').some((range) => {
        const [from, to = from] = range
          .trim()
          .replace(/^U\+/i, '')
          .split('-')
          .map((part) => part.trim());
        const low = parseInt(from!.replaceAll('?', '0'), 16);
        const high = parseInt(to!.replaceAll('?', 'F'), 16);
        return letters.some((letter) => letter >= low && letter <= high);
      });
    })
    .join('\n');
}
