/**
 * BookReader — a custom, book-style PDF viewer.
 *
 * Loads a PDF with pdfjs-dist and hands its pages to <BookCanvas>, which renders
 * them as a real 3D open book with a drag-follow, Apple-Books-style page-curl turn.
 * This component owns the PDF lifecycle, the page-raster pipeline (PageStore), the
 * toolbar, and the reader's *personal* state — saved position, bookmarks and notes
 * (persisted locally per-device via useBookState). The 3D stage + navigation live in
 * BookCanvas.
 *
 * Lazy + light by design:
 *  - pdfjs (and its worker) are dynamically imported only after mount, so nothing
 *    PDF-related ships in the SSR/first-paint bundle.
 *  - The PDF is fetched with range requests (disableAutoFetch), so only the bytes
 *    for the pages being viewed are downloaded — never the whole (60MB+) file.
 *  - Pages are rasterised to GPU textures on demand by PageStore, which bounds both
 *    GPU and JS memory and renders nearest-first so fast flipping never pauses.
 */

import { createContext, useCallback, useContext, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readerQualityLabels } from '@/components/library/reader-quality-labels';
import { Link, useNavigate } from '@tanstack/react-router';
import {
  ArrowLeft,
  Bookmark,
  BookmarkCheck,
  Check,
  ChevronDown,
  Download,
  Info,
  List,
  Maximize2,
  Minimize2,
  MoreHorizontal,
  Minus,
  Plus,
  Search,
  SlidersHorizontal,
  StickyNote,
  Trash2,
} from 'lucide-react';
import type { LibraryBook } from '@/lib/library/library';
import { liquidVTName } from '@/lib/view-transition';
import { PageStore } from '@/lib/library/page-store';
import { isFindShortcut, isReaderKeyBlocked, shouldOpenFind } from '@/lib/library/reader-keys';
import type { FindTarget } from '@/lib/library/find';
import type { FindSource } from '@/lib/library/find-index';
import { useSyncedBookState, type Bookmark as BookmarkT, type Note } from '@/lib/library/reader-store';
import { useSession } from '@/components/Providers';
import { ContinuedNotice } from './ContinuedNotice';
import { usePopPresence } from '@/hooks/usePopPresence';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { BookCanvas } from './BookCanvas';
import { ReaderDetails } from './ReaderDetails';
import { ReaderStagePlaceholder } from './ReaderShell';
import { flyBookClose, signalBookReady, type ClosingPage } from './book-flight';
import { returnToShelf } from './flight-kit';
import { LookMenu } from './LookMenu';
import { ReaderBackdrop } from './ReaderBackdrop';
import { textViewStyle, useAround, useReaderLook } from './useReaderLook';
import { lookColors } from '@/lib/library/reader-look';
import type { PictureBox } from '@/lib/library/page-ambience';
import { ensureFontSheet } from '@/lib/appearance/apply-fonts';
import { Slider } from '@/components/ui/slider';
import { FindPanel } from './FindPanel';
import { ReaderReadingTools, type ReaderTextSource } from '@/components/reading/ReaderReadingTools';
import { pdfItemsToText, type PdfTextItem } from '@/lib/reading/pdf-text';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import '@/components/library/library.css';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';

// Minimal shape of the pdfjs document we use — avoids a hard type dep on pdfjs.
type OutlineNode = { title: string; dest: string | unknown[] | null; items: OutlineNode[] };
type PdfDoc = {
  numPages: number;
  getPage: (n: number) => Promise<PdfPage>;
  getOutline: () => Promise<OutlineNode[] | null>;
  getDestination: (id: string) => Promise<unknown[] | null>;
  getPageIndex: (ref: unknown) => Promise<number>;
};

/** A flattened table-of-contents entry resolved to a 1-based page number. */
export type Chapter = { title: string; page: number; depth: number };
type PdfPage = {
  getViewport: (opts: { scale: number }) => { width: number; height: number };
  getTextContent: () => Promise<{ items: PdfTextItem[] }>;
  render: (opts: { canvasContext: CanvasRenderingContext2D; viewport: unknown; canvas?: HTMLCanvasElement }) => {
    promise: Promise<void>;
  };
};

// Per-quality CAP (px) on the full-res page raster. The reader rasterises each page to
// its actual on-screen size in *device* pixels (see BookCanvas' RasterSizer) so text
// stays crisp on HiDPI/large displays and when zoomed, instead of a one-size-fits-all
// width that under-samples big screens and over-samples small ones. This cap only
// bounds that adaptive width, so a weak device can dial the ceiling — and its GPU-memory
// cost — down. Default is the highest.
export type PageQuality = 'low' | 'medium' | 'high';
const QUALITY_CAP: Record<PageQuality, number> = {
  low: 1600,
  medium: 2600,
  high: 3600,
};
const QUALITY_ORDER: PageQuality[] = ['high', 'medium', 'low'];
const DEFAULT_QUALITY: PageQuality = 'high';

// Never rasterise a full page below this width, so a page still sharpens up nicely the
// instant it's zoomed even from a small viewport.
const MIN_RASTER_WIDTH = 1100;
// GPU-memory budget for the resident full-res pages. A page texture costs
// width × (width / aspect) × 4 bytes; we keep as many resident as fit (clamped 4–6),
// so a 3600px page keeps ~4 resident while a 1600px page keeps the full 6.
const FULL_TEXTURE_BUDGET_BYTES = 320 * 1024 * 1024;

/** Resident full-page count that keeps total texture memory within budget. */
function fullCapForWidth(width: number, aspect: number): number {
  const bytesPerPage = width * (width / Math.max(0.1, aspect)) * 4;
  return Math.max(4, Math.min(6, Math.floor(FULL_TEXTURE_BUDGET_BYTES / bytesPerPage)));
}

/**
 * Adaptive full raster width: the page's on-screen device-pixel width, floored to a
 * readable minimum and capped by the chosen quality tier. `displayWidthPx` is 0 until
 * the WebGL stage has measured itself, in which case we start at the floor.
 */
function rasterWidthFor(displayWidthPx: number, quality: PageQuality): number {
  const wanted = displayWidthPx > 0 ? displayWidthPx : MIN_RASTER_WIDTH;
  return Math.round(Math.max(MIN_RASTER_WIDTH, Math.min(QUALITY_CAP[quality], wanted)));
}

/**
 * Flatten a PDF's outline (bookmarks / table of contents) into chapter markers,
 * resolving each entry's destination to a 1-based page number. Entries that don't
 * resolve to a page are skipped; nested items keep their depth for indentation.
 */
async function buildChapters(pdf: PdfDoc): Promise<Chapter[]> {
  let outline: OutlineNode[] | null = null;
  try {
    outline = await pdf.getOutline();
  } catch {
    return [];
  }
  if (!outline?.length) return [];

  const out: Chapter[] = [];
  const walk = async (nodes: OutlineNode[], depth: number) => {
    for (const node of nodes) {
      try {
        let dest = node.dest;
        if (typeof dest === 'string') dest = await pdf.getDestination(dest);
        const ref = Array.isArray(dest) ? dest[0] : null;
        if (ref) {
          const page = (await pdf.getPageIndex(ref)) + 1;
          if (node.title?.trim()) out.push({ title: node.title.trim(), page, depth });
        }
      } catch {
        /* unresolvable destination — skip this entry */
      }
      if (node.items?.length) await walk(node.items, depth + 1);
    }
  };
  await walk(outline, 0);
  return out;
}

export function BookReader({ book, startPage }: { book: LibraryBook; startPage?: number | undefined }) {
  const { t } = useTranslation("c-library");
  const { t: ts } = useTranslation('find-in-book');
  const navigate = useNavigate();
  const readerRef = useRef<HTMLElement>(null);
  const [numPages, setNumPages] = useState(0);
  const [aspect, setAspect] = useState(0.72); // page width / height (from page 1)
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  // The book (or the error) replaces "Opening book…".
  const arrival = useArrival(status !== 'loading');
  const [single, setSingle] = useState(false);
  const [pageLabel, setPageLabel] = useState('');
  const [curPage, setCurPage] = useState(1);
  // Prefer the book's pre-computed TOC (exact, from metadata); fall back to the PDF's
  // embedded outline only when no TOC was supplied.
  const [chapters, setChapters] = useState<Chapter[]>(() =>
    book.toc.map((tc) => ({ title: tc.title, page: tc.page, depth: tc.depth ?? 0 })),
  );
  const { look, change: changeLook } = useReaderLook('pdf');
  // The pages are printed in black on white: a theme re-inks them on the stage, so it is there at once.
  const colors = look.theme === 'original' ? undefined : lookColors(look);
  const [spread, setSpread] = useState({ left: 0, right: 0 });
  const [editingPage, setEditingPage] = useState(false);
  const [quality, setQuality] = useState<PageQuality>(DEFAULT_QUALITY);
  const [zoom, setZoom] = useState(1);
  // On-screen device-pixel width of a single page, reported by the WebGL stage. Drives
  // the adaptive raster width so pages render at display resolution, not a fixed size.
  const [displayWidth, setDisplayWidth] = useState(0);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const detailsTriggerRef = useRef<HTMLElement | null>(null);
  // Find in book: the panel, the request to focus its field, and the match last chosen.
  const [findOpen, setFindOpen] = useState(false);
  const [findFocus, setFindFocus] = useState(0);
  const [findJump, setFindJump] = useState<FindTarget | null>(null);

  const hasToc = book.toc.length > 0;

  // The reader's personal state for this book: on the device first, synced to their account when signed in.
  const session = useSession();
  const marks = useSyncedBookState(book.slug, { signedIn: Boolean(session.data), pages: numPages });

  // The page-raster pipeline. Created once the PDF is open; owns all page textures.
  const storeRef = useRef<PageStore | null>(null);
  const pdfRef = useRef<PdfDoc | null>(null);
  const [, force] = useReducer((n: number) => n + 1, 0);
  const curPageRef = useRef(1);

  // Imperative jump handle published by BookCanvas (page-jump, chapters, bookmarks,
  // scrubber, resume).
  const seek = useRef<((page: number) => void) | null>(null);
  const goToPage = useCallback((page: number) => seek.current?.(page), []);

  const ensurePage = useCallback((n: number) => storeRef.current?.ensure(n), []);
  const getTex = useCallback((n: number) => storeRef.current?.getTexture(n), []);

  // Single vs two-page: one page when the viewport is narrow (mobile) OR when a
  // two-page spread would be letterboxed by width on a tall/portrait screen — in
  // both cases a single page fills far more of the stage.
  useEffect(() => {
    const apply = () => {
      const tooNarrow = window.innerWidth <= 820;
      const tallerThanSpread = window.innerWidth / window.innerHeight < 2 * aspect;
      setSingle(tooNarrow || tallerThanSpread);
    };
    apply();
    window.addEventListener('resize', apply);
    return () => window.removeEventListener('resize', apply);
  }, [aspect]);

  // Load the PDF (and worker) after mount, then stand up the page store.
  useEffect(() => {
    let cancelled = false;
    // In pdfjs the *loading task* owns destroy(), not the document proxy — calling
    // destroy on the proxy throws ("destroy is not a function"). Track the task.
    let task: { promise: Promise<unknown>; destroy: () => Promise<void> } | null = null;
    (async () => {
      try {
        const pdfjs = await import('pdfjs-dist');
        const workerUrl = (await import('pdfjs-dist/build/pdf.worker.min.mjs?url')).default;
        pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
        task = pdfjs.getDocument({
          url: book.url,
          // Lazy, range-based loading: pull only the bytes needed for the pages being
          // viewed instead of the whole (potentially 60MB+) file. disableAutoFetch
          // stops the background fetch of the rest; disableStream stays off so range
          // requests are used.
          disableAutoFetch: true,
          disableStream: false,
          rangeChunkSize: 262144, // 256KB range chunks
          cMapUrl: '/vendor/pdfjs/cmaps/',
          cMapPacked: true,
          standardFontDataUrl: '/vendor/pdfjs/standard_fonts/',
        });
        const pdf = (await task.promise) as unknown as PdfDoc;
        if (cancelled) return; // cleanup destroys the task
        pdfRef.current = pdf;
        const first = await pdf.getPage(1);
        const vp = first.getViewport({ scale: 1 });
        if (cancelled) return;
        const initialWidth = rasterWidthFor(0, DEFAULT_QUALITY);
        storeRef.current = new PageStore(pdf, {
          fullWidth: initialWidth,
          fullCap: fullCapForWidth(initialWidth, vp.width / vp.height),
          onChange: force,
        });
        setAspect(vp.width / vp.height);
        setNumPages(pdf.numPages);
        setStatus('ready');
        if (!hasToc) {
          void buildChapters(pdf).then((ch) => {
            if (!cancelled) setChapters(ch);
          });
        }
      } catch (err) {
        console.error('Failed to load PDF', err);
        if (!cancelled) setStatus('error');
      }
    })();
    return () => {
      cancelled = true;
      storeRef.current?.destroy();
      storeRef.current = null;
      pdfRef.current = null;
      void task?.destroy().catch(() => {});
    };
  }, [book.url, hasToc]);

  // Tell a book flight in progress (book-flight.ts) that the first page is drawn, so it can land on it. The page
  // store renders asynchronously; wait for its first texture (at most two seconds), then one beat for the GPU.
  useEffect(() => {
    if (status !== 'ready') return;
    let timer = 0;
    let tries = 0;
    const check = () => {
      if (storeRef.current?.getTexture(1) || ++tries > 40) {
        timer = window.setTimeout(signalBookReady, 80);
        return;
      }
      timer = window.setTimeout(check, 50);
    };
    check();
    return () => window.clearTimeout(timer);
  }, [status]);

  // Keep the full raster sized to the page's on-screen resolution. Recomputes when the
  // display width (viewport resize / zoom), the quality cap, or the page aspect change,
  // then re-renders the pages in view so the new sharpness shows immediately rather than
  // only after navigating. Widening re-rasters stale pages; the cap tracks the memory
  // budget for the new width.
  const targetRasterWidth = rasterWidthFor(displayWidth, quality);
  useEffect(() => {
    const store = storeRef.current;
    if (!store) return;
    store.setFull(targetRasterWidth, fullCapForWidth(targetRasterWidth, aspect));
    const c = curPageRef.current;
    for (let d = -1; d <= 4; d++) {
      const p = c + d;
      if (p >= 1 && p <= numPages) store.ensure(p);
    }
  }, [targetRasterWidth, aspect, numPages]);

  // Resume where the reader left off, once both the book and saved state are ready.
  // Guarded so it fires exactly once (and never fights the user's own navigation).
  // Nothing is saved before that: the book opens on page 1, and saving that would replace the place about to be read.
  const resuming = useRef(false);
  const resumed = useRef(false);
  const { ready: marksReady, setPage } = marks;
  useEffect(() => {
    if (resuming.current || status !== 'ready' || !marksReady) return;
    resuming.current = true;
    // A link that names a page (a read-along's part) wins over the saved place.
    const p = startPage ?? marks.state.page;
    requestAnimationFrame(() => {
      resumed.current = true;
      if (p > 1 && p <= numPages) goToPage(p);
      else setPage(curPageRef.current);
    });
  }, [status, marksReady, marks.state.page, numPages, goToPage, startPage, setPage]);

  // The pages on show, for the closing flight (book-flight.ts).
  const spreadRef = useRef({ left: 0, right: 0 });
  const onPageChange = useCallback(
    ({ label, page, left, right }: { label: string; page: number; k: number; left: number; right: number }) => {
      spreadRef.current = { left, right };
      setSpread(spreadRef.current);
      setPageLabel(label);
      setCurPage(page);
      curPageRef.current = page;
      storeRef.current?.setFocus(page);
      if (resumed.current) setPage(page);
    },
    [setPage],
  );

  const { style: aroundStyle, backdrop } = useAround(
    look,
    spread.left ? getTex(spread.left) : undefined,
    spread.right ? getTex(spread.right) : undefined,
    colors,
  );
  const textStyle = useMemo(() => textViewStyle(look), [look]);
  useEffect(() => {
    if (look.font !== 'book') ensureFontSheet(look.font);
  }, [look.font]);

  const loadPageText = useCallback(async (n: number) => {
    const page = await pdfRef.current?.getPage(n);
    if (!page) return '';
    return pdfItemsToText((await page.getTextContent()).items);
  }, []);

  // P13 reading (L1): the selectable-text view reads text a page at a time via pdf.js.
  const textSource = useMemo<ReaderTextSource | null>(
    () =>
      status === 'ready' && numPages > 0
        ? {
            unitLabel: 'page',
            count: numPages,
            current: curPage,
            unitKey: (n) => `p${n}`,
            load: loadPageText,
          }
        : null,
    [status, numPages, curPage, loadPageText],
  );

  // Find in book searches the same page text. Stable per document so the index survives page turns.
  const findSource = useMemo<FindSource | null>(
    () => (status === 'ready' && numPages > 0 ? { count: numPages, load: loadPageText } : null),
    [status, numPages, loadPageText],
  );
  const openFind = useCallback(() => {
    setFindOpen(true);
    setFindFocus((n) => n + 1);
  }, []);
  const findButtonRef = useRef<HTMLButtonElement>(null);
  const closeFind = useCallback((open: boolean) => {
    setFindOpen(open);
    if (!open) {
      setFindJump(null);
      // The panel unmounts with focus inside it; hand focus back to the button that opened it.
      setTimeout(() => findButtonRef.current?.focus(), 0);
    }
  }, []);
  const selectFind = useCallback(
    (target: FindTarget) => {
      setFindJump(target);
      goToPage(target.unit);
    },
    [goToPage],
  );

  const bookmarked = marks.state.bookmarks.some((b) => b.page === curPage);
  const toggleBookmark = useCallback(() => {
    const chapter = [...chapters].reverse().find((c) => c.page <= curPage);
    const label = chapter ? chapter.title : t('page-n', { page: curPage, defaultValue: 'Page {{page}}' });
    marks.toggleBookmark(curPage, label);
  }, [chapters, curPage, marks, t]);

  useEffect(() => {
    const onFullscreen = () => setFullscreen(document.fullscreenElement === readerRef.current);
    document.addEventListener('fullscreenchange', onFullscreen);
    return () => document.removeEventListener('fullscreenchange', onFullscreen);
  }, []);

  const toggleFullscreen = useCallback(async () => {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await readerRef.current?.requestFullscreen();
    } catch {
      /* Browser policy may deny fullscreen. */
    }
  }, []);

  // B bookmarks the page, F toggles fullscreen — the toolbar actions, one key each.
  // Same guard BookCanvas uses for the arrow keys: not while typing or inside a
  // menu/listbox/dialog, and never with a modifier held.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
      if (isReaderKeyBlocked(e.target)) return;
      const key = e.key.toLowerCase();
      if (key === 'b') {
        e.preventDefault();
        toggleBookmark();
      } else if (key === 'f') {
        e.preventDefault();
        void toggleFullscreen();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [toggleBookmark, toggleFullscreen]);

  const setReaderZoom = useCallback((next: number) => {
    setZoom(Math.max(0.8, Math.min(1.5, Math.round(next * 10) / 10)));
  }, []);

  const compact = useMediaQuery('(max-width: 800px)');
  const openDetails = useCallback((trigger: HTMLElement) => {
    detailsTriggerRef.current = trigger;
    setDetailsOpen(true);
  }, []);

  // Header pieces: one set of elements, laid out inline on desktop and folded into the
  // ⋯ menu on a phone, so the two layouts can't drift apart.
  const chapterMenu = (
    <>
      {status === 'ready' && chapters.length > 0 && (
    <ChapterMenu chapters={chapters} curPage={curPage} onJump={goToPage} />
  )}
    </>
  );
  const pageCounter = (
    <>
      {status === 'ready' &&
    (editingPage ? (
      <PageJump
        numPages={numPages}
        curPage={curPage}
        onJump={(p) => {
          goToPage(p);
          setEditingPage(false);
        }}
        onCancel={() => setEditingPage(false)}
      />
    ) : (
      pageLabel && (
        <button
          type="button"
          className="lib-reader__count lib-reader__count--btn"
          onClick={() => setEditingPage(true)}
          title={t("jump-to-page", { defaultValue: "Jump to page" })}
          aria-label={t("jump-to-a-page", { defaultValue: "Jump to a page" })}
        >
          {pageLabel}
        </button>
      )
    ))}
    </>
  );
  const bookmarkButton = (
    <>
      {status === 'ready' && (
    <button
      type="button"
      className={`lib-reader__btn${bookmarked ? ' is-on' : ''}`}
      onClick={toggleBookmark}
      aria-keyshortcuts="B"
      aria-pressed={bookmarked}
      title={bookmarked ? t('remove-bookmark', { defaultValue: 'Remove bookmark' }) : t('add-bookmark', { defaultValue: 'Bookmark this page' })}
      aria-label={bookmarked ? t('remove-bookmark', { defaultValue: 'Remove bookmark' }) : t('add-bookmark', { defaultValue: 'Bookmark this page' })}
    >
      {bookmarked ? <BookmarkCheck size={16} /> : <Bookmark size={16} />}
    </button>
  )}
    </>
  );
  const findButton = (
    <>
      {status === 'ready' && (
    <button
      ref={findButtonRef}
      type="button"
      className={`lib-reader__btn${findOpen ? ' is-on' : ''}`}
      onClick={() => (findOpen ? closeFind(false) : openFind())}
      aria-keyshortcuts="Control+F Meta+F"
      aria-pressed={findOpen}
      title={ts('panel-title', { defaultValue: 'Find in book' })}
      aria-label={ts('panel-title', { defaultValue: 'Find in book' })}
    >
      <Search size={16} />
    </button>
  )}
    </>
  );
  const marksMenu = (
    <>
      {status === 'ready' && (
    <MarksMenu
      bookmarks={marks.state.bookmarks}
      notes={marks.state.notes}
      curPage={curPage}
      onJump={goToPage}
      onRemoveBookmark={marks.removeBookmark}
      onAddNote={marks.addNote}
      onRemoveNote={marks.removeNote}
    />
  )}
    </>
  );
  const readingTools = (
    <ReaderReadingTools
    book={book}
    source={textSource}
    numPages={numPages}
    curPage={curPage}
    ready={status === 'ready'}
    stageEl={readerRef.current?.querySelector<HTMLElement>('.lib-reader__stage') ?? null}
    findJump={findJump}
    textStyle={textStyle}
    rows={compact}
    Dropdown={Dropdown}
  />
  );
  const lookMenu = (
    <>{status === 'ready' && <LookMenu kind="pdf" look={look} onChange={changeLook} Dropdown={Dropdown} />}</>
  );
  const qualityMenu = <>{status === 'ready' && <QualityMenu quality={quality} onChange={setQuality} />}</>;

  return (
    <main
      ref={readerRef}
      tabIndex={-1}
      className="lib-reader"
      data-around={look.around === 'site' ? undefined : look.around}
      style={aroundStyle}
      onKeyDown={(e) => {
        // Mod+F finds in the book only while focus is inside the reader; elsewhere the browser keeps it.
        if (status !== 'ready' || !isFindShortcut(e.nativeEvent) || !shouldOpenFind(e.target)) return;
        e.preventDefault();
        openFind();
      }}
    >
      {backdrop && <ReaderBackdrop backdrop={backdrop} />}
      <header className="lib-reader__bar">
        <Link
          to="/library"
          aria-label={t("back-to-library", { defaultValue: "Back to library" })}
          className="lib-reader__btn"
          onClick={(e) => {
            if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            // The book closes in your hands and flies back onto its shelf (book-flight.ts); under Still, the link.
            const texture = (n: number) => (n > 0 ? storeRef.current?.getTexture(n) : undefined);
            const page = (n: number) => texture(n)?.image as ClosingPage | undefined;
            const pictures = (n: number) => (texture(n)?.userData.pictures ?? []) as PictureBox[];
            const back = () => returnToShelf(() => navigate({ to: '/library', viewTransition: false }));
            const { left, right } = spreadRef.current;
            const flying = flyBookClose(
              { slug: book.slug, title: book.title, hue: book.hue, coverUrl: book.coverUrl, left: page(left), right: page(right), ink: colors && { colors, left: pictures(left), right: pictures(right) } },
              back,
            );
            if (flying) e.preventDefault();
          }}
        >
          <ArrowLeft size={17} />
        </Link>
        <button type="button" className="lib-reader__identity" onClick={(event) => openDetails(event.currentTarget)} aria-label={t('show-book-details', { defaultValue: 'Show book details' })}>
          <span className="lib-reader__title" title={book.title}>{book.title}</span>
        </button>
        <div className="lib-reader__actions">
          {!compact && chapterMenu}
          {pageCounter}
          {bookmarkButton}
          {compact ? (
            <MoreMenu label={t('more-actions', { defaultValue: 'More actions' })}>
              {(close) => (
                <>
                  {chapterMenu}
                  {status === 'ready' && (
                    <MenuRow
                      onClick={() => {
                        close();
                        openFind();
                      }}
                    >
                      <Search size={16} />
                      <span>{ts('panel-title', { defaultValue: 'Find in book' })}</span>
                    </MenuRow>
                  )}
                  {marksMenu}
                  {readingTools}
                  {lookMenu}
                  {qualityMenu}
                  <MenuRow
                    onClick={(event) => {
                      const trigger = event.currentTarget;
                      close();
                      openDetails(trigger);
                    }}
                  >
                    <Info size={16} />
                    <span>{t('book-details', { defaultValue: 'Book details' })}</span>
                  </MenuRow>
                  <MenuRow
                    onClick={() => {
                      close();
                      toggleFullscreen();
                    }}
                  >
                    {fullscreen ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
                    <span>{fullscreen ? t('exit-fullscreen', { defaultValue: 'Exit fullscreen' }) : t('enter-fullscreen', { defaultValue: 'Enter fullscreen' })}</span>
                  </MenuRow>
                  <a href={book.url} download className="lib-reader__row" onClick={close}>
                    <Download size={16} />
                    <span>{t("download-pdf", { defaultValue: "Download PDF" })}</span>
                  </a>
                </>
              )}
            </MoreMenu>
          ) : (
            <>
              {findButton}
              {marksMenu}
              {readingTools}
              {lookMenu}
              {qualityMenu}
              <IconButton icon={Info} label={t('book-details', { defaultValue: 'Book details' })} size="icon-sm" onClick={(event) => openDetails(event.currentTarget)} />
              <button type="button" className="lib-reader__btn lib-reader__desktop-action" onClick={toggleFullscreen} aria-keyshortcuts="F" aria-label={fullscreen ? t('exit-fullscreen', { defaultValue: 'Exit fullscreen' }) : t('enter-fullscreen', { defaultValue: 'Enter fullscreen' })} title={fullscreen ? t('exit-fullscreen', { defaultValue: 'Exit fullscreen' }) : t('enter-fullscreen', { defaultValue: 'Enter fullscreen' })}>
                {fullscreen ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
              </button>
              <a href={book.url} download className="lib-reader__btn" aria-label={t("download-pdf", { defaultValue: "Download PDF" })}>
                <Download size={16} />
              </a>
            </>
          )}
        </div>
      </header>
      <ContinuedNotice page={marks.continuedFrom?.page ?? null} />

      {/* §5.48 liquid-open hero — the shelf book cover morphs into this stage
          (no DOM cover in the WebGL reader, so the stage container is the closest
          stable hero; naming only, no restyle). */}
      <div className="lib-reader__stage" style={{ viewTransitionName: liquidVTName('book', book.slug) }}>
        {status === 'loading' && <ReaderStagePlaceholder book={book} />}
        {status === 'error' && (
          <div className={cn('lib-reader__status', arrival)} role="alert">
            <span>{t("couldnt-open-pdf", { defaultValue: "Couldn't open this PDF." })}</span>
            <a href={book.url} className="lib-reader__fallback" target="_blank" rel="noreferrer">
              {t("open-directly", { defaultValue: "Open it directly →" })}
            </a>
          </div>
        )}
        {status === 'ready' && (
          <>
            <div className={cn('lib-reader__viewport', zoom <= 1 && 'is-fit', arrival)}>
              <BookCanvas
                aspect={aspect}
                single={single}
                numPages={numPages}
                getTex={getTex}
                ensurePage={ensurePage}
                seek={seek}
                zoom={zoom}
                onPageChange={onPageChange}
                onRasterWidth={setDisplayWidth}
                ink={colors}
              />
            </div>
            {numPages > 1 && (
              <ScrubBar
                numPages={numPages}
                curPage={curPage}
                bookmarks={marks.state.bookmarks}
                onScrub={goToPage}
                zoom={zoom}
                onZoom={setReaderZoom}
              />
            )}
          </>
        )}
      </div>
      <FindPanel
        source={findSource}
        unitLabel="page"
        open={findOpen}
        onOpenChange={closeFind}
        onSelect={selectFind}
        focusRequest={findFocus}
      />
      {detailsOpen && (
        <ReaderDetails
          book={book}
          numPages={numPages}
          chapters={chapters}
          portalContainer={readerRef.current}
          returnFocus={detailsTriggerRef.current}
          onJump={goToPage}
          onClose={() => setDetailsOpen(false)}
          sync={marks.sync}
        />
      )}
    </main>
  );
}

/**
 * Bottom scrubber for fast travel through the whole book. Dragging seeks live; the
 * PageStore's low-res preview tier keeps it from ever pausing on a blank page.
 * Bookmark ticks sit under the track so saved spots are easy to land on.
 */
export function ScrubBar({
  numPages,
  curPage,
  bookmarks,
  onScrub,
  zoom,
  onZoom,
}: {
  numPages: number;
  curPage: number;
  bookmarks: BookmarkT[];
  onScrub: (page: number) => void;
  zoom: number;
  onZoom: (zoom: number) => void;
}) {
  const { t } = useTranslation('c-library');
  return (
    <div className="lib-reader__scrub">
      <div className="lib-reader__zoom" aria-label={t('page-size', { defaultValue: 'Page size' })}>
        <IconButton icon={Minus} label={t('make-pages-smaller', { defaultValue: 'Make pages smaller' })} size="icon-sm" onClick={() => onZoom(zoom - 0.1)} disabled={zoom <= 0.8} />
        <button type="button" className="lib-reader__zoom-value" onClick={() => onZoom(1)} aria-label={t('reset-page-size', { defaultValue: 'Reset page size' })}>{Math.round(zoom * 100)}%</button>
        <IconButton icon={Plus} label={t('make-pages-larger', { defaultValue: 'Make pages larger' })} size="icon-sm" onClick={() => onZoom(zoom + 0.1)} disabled={zoom >= 1.5} />
      </div>
      <span className="lib-reader__scrub-num" aria-hidden="true">
        {Math.min(curPage, numPages)}
      </span>
      <div className="lib-reader__scrub-track">
        {bookmarks.map((b) => (
          <span
            key={b.id}
            className="lib-reader__scrub-tick"
            style={{ left: `${((b.page - 1) / Math.max(1, numPages - 1)) * 100}%` }}
            aria-hidden="true"
          />
        ))}
        <Slider
          min={1}
          max={numPages}
          step={1}
          value={[Math.min(curPage, numPages)]}
          onValueChange={([page]) => onScrub(page ?? 1)}
          className="lib-reader__scrub-slider"
          aria-label={t('scrub-pages', { defaultValue: 'Scrub through pages' })}
        />
      </div>
      <span className="lib-reader__scrub-num" aria-hidden="true">
        {numPages}
      </span>
    </div>
  );
}

/** Inline page-number editor shown in place of the counter when jumping to a page. */
function PageJump({
  numPages,
  curPage,
  onJump,
  onCancel,
}: {
  numPages: number;
  curPage: number;
  onJump: (page: number) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation("c-library");
  const [val, setVal] = useState(String(curPage));
  const ref = useRef<HTMLInputElement>(null);
  const done = useRef(false);

  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);

  const commit = () => {
    if (done.current) return;
    done.current = true;
    const n = Number.parseInt(val, 10);
    if (Number.isFinite(n)) onJump(Math.max(1, Math.min(numPages, n)));
    else onCancel();
  };

  return (
    <form
      className="lib-reader__jump"
      onSubmit={(e) => {
        e.preventDefault();
        commit();
      }}
    >
      <Input
    ref={ref}
    type="number"
    min={1}
    max={numPages}
    inputMode="numeric"
    value={val}
    onChange={(e) => setVal(e.target.value)}
    onKeyDown={(e) => {
     if (e.key === 'Escape') {
      done.current = true;
      onCancel();
     }
    }}
    onBlur={commit}
    aria-label={t("go-to-page", { defaultValue: "Go to page (1–{{numPages}})", numPages })}
    
   />
      <span className="lib-reader__jump-total">/ {numPages}</span>
    </form>
  );
}

/** True inside the phone ⋯ menu, where each Dropdown folds open in place instead of
 *  floating a second popover over the first (which would run off a narrow screen). */
const InlineMenuContext = createContext(false);

type DropdownProps = {
  icon: React.ReactNode;
  label: string;
  on?: boolean;
  children: (close: () => void) => React.ReactNode;
  wide?: boolean;
  panelRole?: 'menu' | 'dialog';
};

/** A reusable dropdown shell: a toolbar icon button that toggles a popover menu and
 *  closes on outside-click / Escape. Inside {@link MoreMenu} it renders as a fold-out row. */
export function Dropdown(props: DropdownProps) {
  const inline = useContext(InlineMenuContext);
  return inline ? <FoldRow {...props} /> : <PopoverDropdown {...props} />;
}

function FoldRow({ icon, label, on, children }: DropdownProps) {
  const [open, setOpen] = useState(false);
  return (
    <div className="lib-reader__fold">
      <button
        type="button"
        className={`lib-reader__row${on ? ' is-on' : ''}`}
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        {icon}
        <span>{label}</span>
        <ChevronDown size={14} className="lib-reader__row-chevron" data-open={open || undefined} />
      </button>
      {open && <div className="lib-reader__fold-body">{children(() => setOpen(false))}</div>}
    </div>
  );
}

/** One action in {@link MoreMenu}. */
export function MenuRow({ onClick, children }: { onClick: React.MouseEventHandler<HTMLButtonElement>; children: React.ReactNode }) {
  return (
    <button type="button" className="lib-reader__row" onClick={onClick}>
      {children}
    </button>
  );
}

/** The phone header's ⋯ button and the panel it opens. Its children render as rows. */
export function MoreMenu({ label, children }: { label: string; children: (close: () => void) => React.ReactNode }) {
  const [open, setOpen] = useState(false);
  const { present, state } = usePopPresence(open);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDoc = (e: PointerEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('pointerdown', onDoc);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('pointerdown', onDoc);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  return (
    <div className="lib-reader__chapters" ref={ref}>
      <button
        type="button"
        className={`lib-reader__btn${open ? ' is-on' : ''}`}
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={label}
        title={label}
      >
        <MoreHorizontal size={18} />
      </button>
      {present && (
        <div
          className="lib-reader__chapters-menu lib-reader__more-menu"
          data-motion="pop"
          data-state={state}
          role="menu"
          aria-label={label}
        >
          <InlineMenuContext.Provider value>{children(() => setOpen(false))}</InlineMenuContext.Provider>
        </div>
      )}
    </div>
  );
}

function PopoverDropdown({ icon, label, on, children, wide, panelRole = 'menu' }: DropdownProps) {
  const [open, setOpen] = useState(false);
  // Held mounted for its close (globals.css §7.1); the dismiss listeners below
  // stay on `open`, so a panel on its way out no longer behaves like one.
  const { present, state } = usePopPresence(open);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDoc = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', onDoc);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onDoc);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  return (
    <div className="lib-reader__chapters" ref={ref}>
      <button
        type="button"
        className={`lib-reader__btn${on ? ' is-on' : ''}`}
        onClick={() => setOpen((o) => !o)}
        aria-haspopup={panelRole}
        aria-expanded={open}
        aria-label={label}
        title={label}
      >
        {icon}
      </button>
      {present && (
        <div
          className={`lib-reader__chapters-menu${wide ? ' lib-reader__marks-menu' : ''}`}
          data-motion="pop"
          data-state={state}
          role={panelRole}
          aria-label={label}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}

/** Bookmarks + personal notes panel. Lets a reader jump to, add, and remove both. */
export function MarksMenu({
  bookmarks,
  notes,
  curPage,
  onJump,
  onRemoveBookmark,
  onAddNote,
  onRemoveNote,
}: {
  bookmarks: BookmarkT[];
  notes: Note[];
  curPage: number;
  onJump: (page: number) => void;
  onRemoveBookmark: (id: string) => void;
  onAddNote: (page: number, text: string) => void;
  onRemoveNote: (id: string) => void;
}) {
  const { t } = useTranslation('c-library');
  const [draft, setDraft] = useState('');
  const count = bookmarks.length + notes.length;

  return (
    <Dropdown
      wide
      on={count > 0}
      panelRole="dialog"
      icon={<StickyNote size={16} />}
      label={t('bookmarks-notes', { defaultValue: 'Bookmarks & notes' })}
    >
      {(close) => (
        <div className="lib-marks">
          <section className="lib-marks__section">
            <h3 className="lib-marks__head">{t('bookmarks', { defaultValue: 'Bookmarks' })}</h3>
            {bookmarks.length === 0 ? (
              <p className="lib-marks__empty">{t('no-bookmarks', { defaultValue: 'No bookmarks yet.' })}</p>
            ) : (
              <ul className="lib-marks__list">
                {bookmarks.map((b) => (
                  <li key={b.id} className="lib-marks__item">
                    <button
                      type="button"
                      className="lib-marks__jump"
                      onClick={() => {
                        onJump(b.page);
                        close();
                      }}
                    >
                      <span className="lib-marks__item-title">{b.label}</span>
                      <span className="lib-marks__item-page">{b.page}</span>
                    </button>
                    <IconButton icon={Trash2} label={t('remove-bookmark', { defaultValue: 'Remove bookmark' })} size="icon-sm" onClick={() => onRemoveBookmark(b.id)} />
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="lib-marks__section">
            <h3 className="lib-marks__head">{t('notes', { defaultValue: 'Notes' })}</h3>
            <form
              className="lib-marks__compose"
              onSubmit={(e) => {
                e.preventDefault();
                if (!draft.trim()) return;
                onAddNote(curPage, draft);
                setDraft('');
              }}
            >
              <Textarea aria-label={t('field-page-note', { defaultValue: 'Note for this page' })}
        
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        placeholder={t('note-placeholder', { page: curPage, defaultValue: 'Add a note for page {{page}}…' })}
        rows={2}
       />
              <button type="submit" className="lib-marks__add" disabled={!draft.trim()}>
                <Plus size={14} /> {t('add-note', { defaultValue: 'Add note' })}
              </button>
            </form>
            {notes.length > 0 && (
              <ul className="lib-marks__list">
                {notes.map((n) => (
                  <li key={n.id} className="lib-marks__item lib-marks__item--note">
                    <button
                      type="button"
                      className="lib-marks__jump"
                      onClick={() => {
                        onJump(n.page);
                        close();
                      }}
                    >
                      <span className="lib-marks__note-text">{n.text}</span>
                      <span className="lib-marks__item-page">{t('page-n', { page: n.page, defaultValue: 'Page {{page}}' })}</span>
                    </button>
                    <IconButton icon={Trash2} label={t('remove-note', { defaultValue: 'Remove note' })} size="icon-sm" onClick={() => onRemoveNote(n.id)} />
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}
    </Dropdown>
  );
}

/** Dropdown to pick the page raster quality (sharpness vs. memory). Defaults high. */
function QualityMenu({ quality, onChange }: { quality: PageQuality; onChange: (q: PageQuality) => void }) {
  const { t } = useTranslation("c-library");
  const qualityLabels = readerQualityLabels(t);
  return (
    <Dropdown icon={<SlidersHorizontal size={16} />} label={t('page-quality', { defaultValue: 'Page quality' })}>
      {(close) => (
        <ul className="lib-reader__quality-menu" aria-label={t('page-quality', { defaultValue: 'Page quality' })}>
          {QUALITY_ORDER.map((q) => (
            <li key={q}>
              <button
                type="button"
                role="menuitemradio"
                aria-checked={q === quality}
                className={`lib-reader__chapter${q === quality ? ' is-active' : ''}`}
                onClick={() => {
                  onChange(q);
                  close();
                }}
              >
                <span className="lib-reader__chapter-title">{qualityLabels[q]}</span>
                {q === quality && <Check size={14} className="lib-reader__chapter-page" />}
              </button>
            </li>
          ))}
        </ul>
      )}
    </Dropdown>
  );
}

/** Dropdown listing the parsed TOC; jumps to a chapter's page on select. */
export function ChapterMenu({
  chapters,
  curPage,
  onJump,
}: {
  chapters: Chapter[];
  curPage: number;
  onJump: (page: number) => void;
}) {
  const { t } = useTranslation("c-library");

  // Active chapter = the last one whose start page we've reached.
  let activeIdx = -1;
  chapters.forEach((c, i) => {
    if (c.page <= curPage) activeIdx = i;
  });

  return (
    <Dropdown icon={<List size={16} />} label={t('chapters', { defaultValue: 'Chapters' })}>
      {(close) => (
        <ul className="lib-reader__chapters-list" aria-label={t('chapters', { defaultValue: 'Chapters' })}>
          {chapters.map((c, i) => (
            <li key={`${c.page}-${i}`}>
              <button
                type="button"
                role="menuitem"
                aria-current={i === activeIdx ? 'page' : undefined}
                className={`lib-reader__chapter${i === activeIdx ? ' is-active' : ''}`}
                style={{ paddingLeft: `${14 + c.depth * 14}px` }}
                onClick={() => {
                  onJump(c.page);
                  close();
                }}
              >
                <span className="lib-reader__chapter-title">{c.title}</span>
                <span className="lib-reader__chapter-page">{c.page}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Dropdown>
  );
}
