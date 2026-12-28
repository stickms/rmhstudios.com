/**
 * RMH Studios — Library, measuring an EPUB (client-only).
 *
 * Lays every section of a book out once, at the size of a page of the 3D book, and notes how many screens it takes and
 * which screen each place, and each entry of the book's contents, starts on (`EpubLayout` in ./epub-pages).
 *
 * It uses epub-ts's own `Layout` and `Contents` in one hidden frame at a time, so a section breaks exactly where the
 * rendition will break it. Going through the rendition gives the same numbers in three times as long: 13 s against 4.4
 * for the complete Shakespeare (an ordinary novel takes under one), and side by side frames gain nothing, because the
 * time is the browser's layout.
 */

/* eslint-disable @typescript-eslint/no-explicit-any */

import type { Contents, Layout, Rendition } from '@likecoin/epub-ts';
import { orFallback } from '@/lib/errors/settle';
import { EpubPages, type EpubLayout } from './epub-pages';

/** What makes a section with no words worth a page. */
const PICTURE = 'img, svg, video, canvas, object';

export interface NavEntry {
  title: string;
  href: string;
  depth: number;
}

interface MeasureOptions {
  book: any;
  rendition: Pick<Rendition, 'determineLayoutProperties'>;
  /** The module, for its `Contents` and `Layout` classes. */
  lib: { Contents: typeof Contents; Layout: typeof Layout };
  host: HTMLElement;
  width: number;
  height: number;
  nav: NavEntry[];
  signal?: AbortSignal | undefined;
}

/** Which screen a rectangle of a laid out section is on, from 0. */
type ScreenAt = (rect: DOMRect | undefined) => number;

function loadFrame(host: HTMLElement, html: string, width: number, height: number): Promise<HTMLIFrameElement> {
  const frame = document.createElement('iframe');
  frame.setAttribute('sandbox', 'allow-same-origin');
  frame.setAttribute('scrolling', 'no');
  frame.style.cssText = `border:0;overflow:hidden;width:${width}px;height:${height}px`;
  return new Promise((resolve) => {
    frame.onload = () => resolve(frame);
    frame.srcdoc = html;
    host.append(frame);
  });
}

/** The rectangle a place starts at: its first character's, or the first thing in it that takes up room. */
function startRect(contents: Contents, cfi: string, rtl: boolean): DOMRect | undefined {
  const range: Range | undefined = contents.range(cfi);
  if (!range) return undefined;
  if (rtl) {
    // The library looks for a place at the left edge of its box. In a right-to-left book that is where the place ends,
    // on the next screen if it runs over, and that is the screen readers saw when they saved the number.
    const { left, top } = range.getBoundingClientRect();
    return new DOMRect(left, top, 1, 1);
  }
  const { startContainer: node, startOffset: at } = range;
  const visible = (r: Range) => [...r.getClientRects()].find((rect) => rect.width > 0 || rect.height > 0);
  if (node.nodeType === Node.TEXT_NODE && at < (node.textContent?.length ?? 0)) {
    const first = range.cloneRange();
    first.setEnd(node, at + 1);
    const rect = visible(first);
    if (rect) return rect;
  }
  return visible(range);
}

export async function measureEpub(opts: MeasureOptions): Promise<EpubLayout> {
  const { book, rendition, lib, host, width, height, nav, signal } = opts;
  const layout = new lib.Layout(rendition.determineLayoutProperties(book.packaging.metadata));
  layout.calculate(width, height, undefined);
  const load = book.load.bind(book);

  const places = new Map<string, string[]>();
  for (const cfi of (book.locations._locations as string[] | undefined) ?? []) {
    const base = cfi.slice('epubcfi('.length, cfi.indexOf('!'));
    places.set(base, [...(places.get(base) ?? []), cfi]);
  }
  const entries = new Map<number, { entry: number; id: string }[]>();
  nav.forEach(({ href }, entry) => {
    const section = book.spine.get(href);
    if (!section) return;
    entries.set(section.index, [...(entries.get(section.index) ?? []), { entry, id: href.split('#')[1] ?? '' }]);
  });

  const out: EpubLayout = { sections: [], starts: [], contents: nav.map(() => 0) };
  let before = 0;
  for (const section of book.spine.spineItems) {
    signal?.throwIfAborted();
    // Outside the reading order (notes, a cover the book shows elsewhere): never part of the pages.
    if (!section.linear) continue;
    const cfis = places.get(section.cfiBase) ?? [];
    let screens = 1;
    let screenAt: ScreenAt = () => 0;
    let frame: HTMLIFrameElement | null = null;
    if (!book.locations.isPrePaginated(section)) {
      // A section that cannot be read takes no page, as before; the rest of the book still opens.
      const html: string | null = await orFallback(section.render(load), null, { source: 'library:epub-layout' });
      if (html === null) continue;
      frame = await loadFrame(host, html, width, height);
      const doc = frame.contentDocument;
      if (!doc?.body || (!doc.body.textContent?.trim() && !doc.querySelector(PICTURE))) {
        frame.remove();
        continue;
      }
      const contents = new lib.Contents(doc, doc.body, section.cfiBase, section.index);
      layout.format(contents, section);
      // The book's own fonts change where its lines break, and the first line laid out is what asks for them.
      await doc.fonts?.ready;
      const vertical = String(contents.writingMode()).startsWith('vertical');
      const rtl = !vertical && layout.settings.direction === 'rtl';
      const length = vertical ? contents.textHeight() : contents.textWidth();
      // One pixel of grace, for rounding: the library's own numbers are whole pages.
      screens = Math.max(1, Math.ceil((length - 1) / (vertical ? height : width)));
      screenAt = (rect) => {
        if (!rect) return 0;
        const at = vertical ? rect.top / height : (rtl ? width - rect.right : rect.left) / width;
        return Math.max(0, Math.min(screens - 1, Math.floor(at + 0.001)));
      };
      for (const cfi of cfis) out.starts.push(before + 1 + screenAt(startRect(contents, cfi, rtl)));
      for (const { entry, id } of entries.get(section.index) ?? []) {
        const target = id ? doc.getElementById(decodeURIComponent(id)) : null;
        out.contents[entry] = before + 1 + (target ? screenAt(target.getClientRects()[0]) : 0);
      }
      contents.destroy();
      frame.remove();
      section.unload();
    } else {
      for (const _ of cfis) out.starts.push(before + 1);
      for (const { entry } of entries.get(section.index) ?? []) out.contents[entry] = before + 1;
    }
    out.sections.push({ index: section.index, screens });
    before += screens;
  }
  // An entry whose section has no page of its own opens the next one that has.
  const pages = new EpubPages(out);
  nav.forEach(({ href }, entry) => {
    if (out.contents[entry] === 0) out.contents[entry] = pages.screenOfSection(book.spine.get(href)?.index ?? 0);
  });
  // Places run forward through the book; a floated or absolutely placed first letter must not send one backwards.
  for (let i = 1; i < out.starts.length; i += 1) out.starts[i] = Math.max(out.starts[i]!, out.starts[i - 1]!);
  return out;
}
