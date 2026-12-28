/**
 * RMH Studios — Library, EPUB → 3D-book raster engine (client-only).
 *
 * Renders an EPUB into the SAME 3D page-curl book as PDFs. epub-ts (a maintained epub.js) is
 * the engine: it opens the archive, exposes the table of contents, and lays each page out
 * in a hidden, fixed-size rendition. We draw that rendition to a canvas
 * (./epub-snapshot), turn it into a GPU texture, and hand it to BookCanvas exactly
 * like a rasterised PDF page.
 *
 * A page here is a SCREEN of that rendition, so no two pages show the same text. What is
 * saved and synced is not the screen number but the place (`EpubPages`, ./epub-pages).
 *
 * Because a single epub-ts rendition is shared, page rasterisation is serialised
 * (one navigation + snapshot at a time), nearest-the-current-page first, with the
 * same bounded LRU + deferred-dispose discipline as the PDF PageStore so GPU memory
 * stays bounded.
 *
 * Heavy DOM/Canvas/WebGL work — import from the browser only.
 */

/* eslint-disable @typescript-eslint/no-explicit-any */

import * as THREE from 'three';
import { bookStyle, layoutPart, READER_SHEETS, styleSection, type BookLook, type BookStyle } from './book-style';
import { layoutKey, readLayout, writeLayout } from './epub-layout-cache';
import { measureEpub, type NavEntry } from './epub-layout';
import { EpubPages } from './epub-pages';
import { SectionSnapshot } from './epub-snapshot';

export type EpubToc = { title: string; page: number; depth: number };
export type EpubInit = {
  store: EpubRasterStore;
  /** Between a page of this book on this device and what is saved for it. */
  pages: EpubPages;
  numPages: number;
  aspect: number;
  title: string;
  toc: EpubToc[];
};
// Page geometry: a paperback-ish ratio. Height in CSS px sets the layout box; the
// snapshot scale lifts it to a crisp bitmap.
const PAGE_H = 1180;
const PAGE_ASPECT = 0.64;
const PAGE_W = Math.round(PAGE_H * PAGE_ASPECT);
const SNAP_SCALE = 1.6;
const CACHE_CAP = 10;
const PRUNE_WINDOW = 12;
const LOCATION_CHARS = 1200;

function configureTexture(tex: THREE.Texture): void {
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.minFilter = THREE.LinearFilter;
  tex.magFilter = THREE.LinearFilter;
  tex.generateMipmaps = false;
  tex.anisotropy = 4;
  tex.flipY = false;
  tex.needsUpdate = true;
}

/**
 * Readers' places, bookmarks and notes are saved as the number of one of these, so the numbering must not move: a
 * section with no text (a cover picture) has never had one here, and epub-ts would give it one.
 */
export function keepPageNumbers(locations: { parse: (contents: Element, cfiBase: string, chars?: number) => string[] }) {
  const parse = locations.parse.bind(locations);
  locations.parse = (contents, ...rest) =>
    contents.ownerDocument.querySelector('body')?.textContent?.trim() ? parse(contents, ...rest) : [];
}

/** The book's own contents, flattened (capped, as the menu is a plain list). */
function navEntries(book: any): NavEntry[] {
  const flat: NavEntry[] = [];
  const walk = (items: any[], depth: number) => {
    for (const it of items) {
      if (it.label?.trim() && it.href) flat.push({ title: it.label.trim(), href: it.href, depth });
      if (it.subitems?.length) walk(it.subitems, depth + 1);
    }
  };
  walk(book.navigation?.toc ?? [], 0);
  return flat.slice(0, 80);
}

type Rec = { texture: THREE.Texture; bitmap: ImageBitmap; era: number };

export class EpubRasterStore {
  private book: any;
  private rendition: any;
  private host: HTMLDivElement;
  private snapshot = new SectionSnapshot();
  readonly numPages: number;
  readonly aspect = PAGE_ASPECT;

  private cache = new Map<number, Rec>(); // 1-based page → texture
  private inflight = new Set<number>();
  private queue: number[] = [];
  private busy = false;
  private focus = 1;
  private destroyed = false;
  /** What the sections are written with; read by the hook that writes it. */
  private readonly style: { look: BookLook; css: BookStyle };
  /** Raised by a change of colours, so a page drawn before it is known to be old. */
  private era = 0;
  private restyled = false;

  private trash: Rec[] = [];
  private trashTimer: ReturnType<typeof setTimeout> | null = null;
  private notifyScheduled = false;
  private onChange: () => void = () => {};

  private constructor(
    book: any,
    rendition: any,
    host: HTMLDivElement,
    readonly pages: EpubPages,
    style: { look: BookLook; css: BookStyle },
    private readonly page: { width: number; height: number },
  ) {
    this.style = style;
    this.book = book;
    this.rendition = rendition;
    this.host = host;
    this.numPages = pages.numPages;
  }

  /** Open an EPUB and prepare it for rasterised 3D rendering. */
  static async open(
    data: ArrayBuffer,
    opts: { slug: string; look: BookLook; onChange?: () => void; signal?: AbortSignal },
  ): Promise<EpubInit> {
    const lib = (await import('@likecoin/epub-ts')) as any;
    const { look } = opts;
    // Larger text is a smaller page drawn larger, so everything on it grows by the same amount.
    const width = Math.round(PAGE_W / look.size);
    const height = Math.round(PAGE_H / look.size);
    const style = { look, css: await bookStyle(look) };
    opts.signal?.throwIfAborted();
    const host = document.createElement('div');
    Object.assign(host.style, {
      position: 'fixed',
      left: '-10000px',
      top: '0',
      width: `${width}px`,
      height: `${height}px`,
      overflow: 'hidden',
      background: look.page,
      zIndex: '-1',
      pointerEvents: 'none',
    } as CSSStyleDeclaration);
    document.body.appendChild(host);

    const key = layoutKey(data.byteLength, width, height, layoutPart(look));
    const book = lib.default(data);
    await book.ready;
    book.spine.hooks.content.register((doc: Document) => styleSection(doc, style.css));
    const rendition = book.renderTo(host, {
      width,
      height,
      flow: 'paginated',
      spread: 'none',
      allowScriptedContent: false,
    });
    await rendition.display();
    const nav = navEntries(book);
    let layout = await readLayout(opts.slug, key);
    if (!layout) {
      try {
        keepPageNumbers(book.locations);
        await book.locations.generate(LOCATION_CHARS);
        layout = await measureEpub({
          book,
          rendition,
          lib,
          host,
          width,
          height,
          nav,
          signal: opts.signal,
        });
      } catch (err) {
        rendition.destroy();
        book.destroy();
        host.remove();
        throw err;
      }
      void writeLayout(opts.slug, key, layout);
    }
    const pages = new EpubPages(layout);

    const store = new EpubRasterStore(book, rendition, host, pages, style, { width, height });
    store.onChange = opts.onChange ?? (() => {});

    return {
      store,
      pages,
      numPages: pages.numPages,
      aspect: PAGE_ASPECT,
      title: (book.packaging?.metadata?.title as string) || '',
      toc: nav.map(({ title, depth }, i) => ({ title, page: pages.screenOfContents(i), depth })),
    };
  }

  // ─── plain text, for the reader's highlight / note text view ────────────────

  /** Number of spine documents (chapters) in the book. */
  get chapterCount(): number {
    return this.book.spine?.length ?? this.book.spine?.spineItems?.length ?? 0;
  }

  /** 0-based spine index of the chapter containing a 1-based page. */
  chapterIndexForPage(page: number): number {
    return this.pages.sectionOf(page).index;
  }

  /** 1-based page on which a chapter (0-based spine index) starts. */
  pageForChapter(index: number): number {
    return this.pages.screenOfSection(index);
  }

  /** Plain text of one chapter: block elements as paragraphs, blank-line separated. */
  async chapterText(index: number): Promise<string> {
    const section = this.book.spine.get(index);
    if (!section) return '';
    const root: Element | undefined = await section.load(this.book.load.bind(this.book));
    if (!root) return '';
    const BLOCKS = 'p,h1,h2,h3,h4,h5,h6,li,blockquote,pre,figcaption,dd,dt';
    const paras: string[] = [];
    root.querySelectorAll(BLOCKS).forEach((el) => {
      // Leaf blocks only, so <blockquote><p> is not read twice.
      if (el.querySelector(BLOCKS)) return;
      const text = (el.textContent ?? '').replace(/\s+/g, ' ').trim();
      if (text) paras.push(text);
    });
    if (paras.length) return paras.join('\n\n');
    const own = root.cloneNode(true) as Element;
    own.querySelectorAll(READER_SHEETS).forEach((el) => el.remove());
    return (own.textContent ?? '').replace(/[ \t]+/g, ' ').trim();
  }

  setFocus(page: number): void {
    this.focus = page;
  }

  getTexture(n: number): THREE.Texture | undefined {
    const rec = this.cache.get(n);
    if (rec) {
      this.cache.delete(n);
      this.cache.set(n, rec);
      return rec.texture;
    }
    return undefined;
  }

  ensure(n: number): void {
    if (this.destroyed || n < 1 || n > this.numPages) return;
    if (this.cache.get(n)?.era === this.era || this.inflight.has(n)) return;
    if (this.queue.includes(n)) return;
    this.inflight.add(n);
    this.queue.push(n);
    void this.pump();
  }

  /** Whether `look` breaks lines where this one does. If not, the book has to be opened again with it. */
  sameLayout(look: BookLook): boolean {
    return layoutPart(look) === layoutPart(this.style.look);
  }

  /** Other colours on the same pages. The old ones stay on show until each is drawn again. */
  async recolor(look: BookLook): Promise<void> {
    const was = this.style.look;
    if (look.page === was.page && look.text === was.text && look.bookColors === was.bookColors) return;
    const css = await bookStyle(look);
    if (this.destroyed) return;
    Object.assign(this.style, { look, css });
    this.era += 1;
    this.restyled = true;
    this.host.style.background = look.page;
    for (const n of this.cache.keys()) this.ensure(n);
  }

  /** Let go of the sections written in the old colours, so the next one shown is written again. */
  private restyle(): void {
    this.restyled = false;
    this.rendition.clear();
    for (const section of this.book.spine.spineItems) section.unload();
  }

  destroy(): void {
    this.destroyed = true;
    this.queue = [];
    this.inflight.clear();
    for (const rec of this.cache.values()) this.trash.push(rec);
    this.cache.clear();
    if (this.trashTimer) clearTimeout(this.trashTimer);
    this.flushTrash();
    try {
      this.rendition?.destroy();
      this.book?.destroy();
    } catch {
      /* ignore */
    }
    this.host.remove();
  }

  // ─── rasterisation loop (single rendition → strictly serial) ─────────────────
  private async pump(): Promise<void> {
    if (this.busy || this.destroyed || this.queue.length === 0) return;
    // Prune pages the reader has scrolled far past.
    this.queue = this.queue.filter((n) => {
      const near = Math.abs(n - this.focus) <= PRUNE_WINDOW;
      if (!near) this.inflight.delete(n);
      return near;
    });
    if (this.queue.length === 0) return;
    // Nearest the focus first.
    let bi = 0;
    let best = Infinity;
    for (let i = 0; i < this.queue.length; i++) {
      const d = Math.abs(this.queue[i] - this.focus);
      if (d < best) {
        best = d;
        bi = i;
      }
    }
    const n = this.queue.splice(bi, 1)[0];
    this.busy = true;
    let again = false;
    try {
      again = await this.rasterize(n);
    } catch {
      /* leave page absent; a later ensure() can retry */
    } finally {
      this.inflight.delete(n);
      this.busy = false;
      if (again) this.ensure(n);
      if (!this.destroyed && this.queue.length) void this.pump();
    }
  }

  /** Move the section on screen to one of its screens, counted from 0 in the reading direction. */
  private showScreen(at: number): void {
    const { manager } = this.rendition;
    const { container, settings, layout } = manager;
    if (settings.axis === 'vertical') return manager.scrollTo(0, at * layout.height, true);
    if (settings.direction !== 'rtl') return manager.scrollTo(at * layout.delta, 0, true);
    // Browsers count a right-to-left box's scroll down from zero; the library knows the older way round too.
    const fromStart = settings.rtlScrollType === 'default';
    manager.scrollTo(fromStart ? container.scrollWidth - (at + 1) * layout.delta : -at * layout.delta, 0, true);
  }

  /** Draw a page into the cache. True if its colours were changed meanwhile, so that it has to be drawn again. */
  private async rasterize(n: number): Promise<boolean> {
    if (this.restyled) this.restyle();
    const { era } = this;
    const { index, at } = this.pages.sectionOf(n);
    await this.rendition.display(index);
    if (this.destroyed) return false;
    this.showScreen(at);
    // Let the iframe lay out + fonts settle before snapshotting.
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await this.host.querySelector('iframe')?.contentDocument?.fonts?.ready;
    if (this.destroyed) return false;

    const canvas = await this.snapshot.draw(this.rendition.manager.container, {
      background: this.style.look.page,
      ...this.page,
      scale: (SNAP_SCALE * PAGE_W) / this.page.width,
    });
    if (this.destroyed) return false;
    // The colours changed while this one was being drawn: it goes round again.
    if (era !== this.era) return true;

    const bitmap = await createImageBitmap(canvas, { imageOrientation: 'flipY' });
    if (this.destroyed) {
      bitmap.close();
      return false;
    }
    const texture = new THREE.Texture(bitmap);
    configureTexture(texture);
    const prev = this.cache.get(n);
    if (prev) this.trash.push(prev);
    this.cache.set(n, { texture, bitmap, era });
    while (this.cache.size > CACHE_CAP) {
      const oldest = this.cache.keys().next().value as number | undefined;
      if (oldest === undefined || oldest === n) break;
      const rec = this.cache.get(oldest)!;
      this.cache.delete(oldest);
      this.trash.push(rec);
    }
    this.scheduleTrash();
    this.notify();
    return false;
  }

  private notify(): void {
    if (this.notifyScheduled || this.destroyed) return;
    this.notifyScheduled = true;
    requestAnimationFrame(() => {
      this.notifyScheduled = false;
      if (!this.destroyed) this.onChange();
    });
  }

  private scheduleTrash(): void {
    if (this.trashTimer || this.destroyed) return;
    this.trashTimer = setTimeout(() => {
      this.trashTimer = null;
      this.flushTrash();
    }, 400);
  }

  private flushTrash(): void {
    const items = this.trash;
    this.trash = [];
    for (const rec of items) {
      rec.texture.dispose();
      try {
        rec.bitmap.close();
      } catch {
        /* already closed */
      }
    }
  }
}
