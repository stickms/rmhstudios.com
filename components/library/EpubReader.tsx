/**
 * EpubReader — reads an EPUB inside the same 3D page-curl book as PDFs.
 *
 * EPUBs are reflowable, so they can't be dropped into the fixed-page 3D book
 * directly. Instead the EpubRasterStore (epub-ts) lays the book out in screens
 * and rasterises each page to a GPU texture, which we hand to <BookCanvas> — the
 * exact same drag-follow curl renderer the PDF reader uses. The reader therefore
 * shares the PDF toolbar, navigation, scrubber and personalization (resume,
 * bookmarks, notes and appearance).
 *
 * Every page number in this file is a screen of this device. What is saved is the place behind it (`EpubPages`), so the
 * two are converted here, on the way in and out of `marks`, and nowhere else.
 *
 * Client-only; mounted by the library reader route when a book's format is "epub".
 */

import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { ArrowLeft, Bookmark, BookmarkCheck, Download, Info, Maximize2, Minimize2, Search } from 'lucide-react';
import type { LibraryBook } from '@/lib/library/library';
import { EpubRasterStore, type EpubToc } from '@/lib/library/epub-raster';
import type { BookLook } from '@/lib/library/book-style';
import { lookColors, type ReaderLook } from '@/lib/library/reader-look';
import { ensureFontSheet } from '@/lib/appearance/apply-fonts';
import { LookMenu } from './LookMenu';
import { ReaderBackdrop } from './ReaderBackdrop';
import { textViewStyle, useAround, useReaderLook } from './useReaderLook';
import type { EpubPages } from '@/lib/library/epub-pages';
import { useSyncedBookState } from '@/lib/library/reader-store';
import { useSession } from '@/components/Providers';
import { ContinuedNotice } from './ContinuedNotice';
import { isFindShortcut, shouldOpenFind } from '@/lib/library/reader-keys';
import type { FindTarget } from '@/lib/library/find';
import type { FindSource } from '@/lib/library/find-index';
import { BookCanvas } from './BookCanvas';
import { Dropdown, MarksMenu, MenuRow, MoreMenu, ChapterMenu, ScrubBar, type Chapter } from './BookReader';
import { ReaderDetails } from './ReaderDetails';
import { FindPanel } from './FindPanel';
import { ReaderReadingTools, type ReaderTextSource } from '@/components/reading/ReaderReadingTools';
import { useArrival } from '@/components/ui/arrive';
import { ReaderStagePlaceholder } from './ReaderShell';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { cn } from '@/lib/utils';
import '@/components/library/library.css';
import { IconButton } from '@/components/ui/icon-button';

/** Wait this long after the last press before setting the book again: the size buttons are pressed in runs. */
const SETTLE_MS = 350;

const bookLook = (look: ReaderLook): BookLook => ({
  ...lookColors(look),
  bookColors: look.theme === 'original',
  font: look.font,
  size: look.size,
  line: look.line,
});

export function EpubReader({ book, startPage }: { book: LibraryBook; startPage?: number | undefined }) {
  const { t } = useTranslation('c-library');
  const { t: ts } = useTranslation('find-in-book');
  const readerRef = useRef<HTMLElement>(null);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  // The book (or the error) replaces "Opening book…".
  const arrival = useArrival(status !== 'loading');
  const [pages, setPages] = useState<EpubPages | null>(null);
  const numPages = pages?.numPages ?? 0;
  const [aspect, setAspect] = useState(0.64);
  const [single, setSingle] = useState(true);
  const [pageLabel, setPageLabel] = useState('');
  const [curPage, setCurPage] = useState(1);
  const [chapters, setChapters] = useState<Chapter[]>([]);
  const { look, change: changeLook } = useReaderLook('epub');
  const lookRef = useRef(look);
  lookRef.current = look;
  const [setting, setSetting] = useState(false);
  const [spread, setSpread] = useState({ left: 0, right: 0 });
  const [zoom, setZoom] = useState(1);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const detailsTriggerRef = useRef<HTMLElement | null>(null);
  // Find in book: the panel, the request to focus its field, and the match last chosen.
  const [findOpen, setFindOpen] = useState(false);
  const [findFocus, setFindFocus] = useState(0);
  const [findJump, setFindJump] = useState<FindTarget | null>(null);

  // The reader's personal state for this book: on the device first, synced to their account when signed in.
  const session = useSession();
  const marks = useSyncedBookState(book.slug, {
    signedIn: Boolean(session.data),
    pages: numPages,
  });
  const storeRef = useRef<EpubRasterStore | null>(null);
  const [, force] = useReducer((n: number) => n + 1, 0);
  const curPageRef = useRef(1);

  const seek = useRef<((page: number) => void) | null>(null);
  const goToPage = useCallback((page: number) => seek.current?.(page), []);
  const ensurePage = useCallback((n: number) => storeRef.current?.ensure(n), []);
  const getTex = useCallback((n: number) => storeRef.current?.getTexture(n), []);

  // Single vs two-page spread — same responsive rule as the PDF reader.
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

  /** Put a laid-out book on the stage, in place of the one there. */
  const show = useCallback(
    (init: Awaited<ReturnType<typeof EpubRasterStore.open>>) => {
      const old = storeRef.current;
      storeRef.current = init.store;
      setAspect(init.aspect);
      setPages(init.pages);
      // Prefer the book's pre-computed TOC; else the EPUB's own nav mapped to pages.
      const toc: Chapter[] = book.toc.length
        ? book.toc.map((tc) => ({ title: tc.title, page: init.pages.screenOf(tc.page), depth: tc.depth ?? 0 }))
        : init.toc.map((e: EpubToc) => ({ title: e.title, page: e.page, depth: e.depth }));
      setChapters(toc);
      old?.destroy();
    },
    [book.toc],
  );

  // Load + paginate the EPUB, then stand up the raster store.
  const fileRef = useRef<ArrayBuffer | null>(null);
  useEffect(() => {
    const leaving = new AbortController();
    setStatus('loading');
    (async () => {
      try {
        const res = await fetch(book.url, { signal: leaving.signal });
        if (!res.ok) throw new Error(`fetch ${res.status}`);
        const buf = await res.arrayBuffer();
        const init = await EpubRasterStore.open(buf, {
          slug: book.slug,
          signal: leaving.signal,
          look: bookLook(lookRef.current),
          onChange: force,
        });
        if (leaving.signal.aborted) {
          init.store.destroy();
          return;
        }
        fileRef.current = buf;
        show(init);
        setStatus('ready');
      } catch (err) {
        if (leaving.signal.aborted) return;
        console.error('Failed to load EPUB', err);
        setStatus('error');
      }
    })();
    return () => {
      leaving.abort();
      storeRef.current?.destroy();
      storeRef.current = null;
    };
  }, [book.slug, book.url, show]);

  // Follow the reader's look. Colours go onto the pages as they are. Another face, size or spacing moves every line, so
  // the book is laid out again beside the one being read, which stays on the stage until the new one is ready.
  const resuming = useRef(false);
  const resumed = useRef(false);
  const opened = useRef(false);
  useEffect(() => {
    const store = storeRef.current;
    const file = fileRef.current;
    if (status !== 'ready' || !store || !file) return;
    const next = bookLook(look);
    if (store.sameLayout(next)) {
      setSetting(false);
      // A drag in the colour picker sends many; each one draws the pages on show again.
      const settled = setTimeout(() => void store.recolor(next), 80);
      return () => clearTimeout(settled);
    }
    const newer = new AbortController();
    const timer = setTimeout(() => {
      setSetting(true);
      EpubRasterStore.open(file, { slug: book.slug, signal: newer.signal, look: next, onChange: force }).then(
        (init) => {
          if (newer.signal.aborted) return init.store.destroy();
          // Back to the saved place, which is the page on show, on whichever screen now holds it.
          resuming.current = false;
          resumed.current = false;
          show(init);
          setSetting(false);
        },
        (err: unknown) => {
          if (newer.signal.aborted) return;
          console.error('Failed to set the EPUB again', err);
          setSetting(false);
        },
      );
    }, SETTLE_MS);
    return () => {
      clearTimeout(timer);
      newer.abort();
    };
  }, [look, status, book.slug, show]);
  const { style: aroundStyle, backdrop } = useAround(
    look,
    spread.left ? getTex(spread.left) : undefined,
    spread.right ? getTex(spread.right) : undefined,
    undefined,
  );
  const textStyle = useMemo(() => textViewStyle(look), [look]);
  useEffect(() => {
    if (look.font !== 'book') ensureFontSheet(look.font);
  }, [look.font]);

  // Save the first page on show, unless the saved place is on show already: a place from another device, or from
  // before pages were screens, then keeps its own number.
  const savePlace = useCallback(
    (first: number, last: number) => {
      if (!pages) return;
      const saved = marks.getState();
      const at = saved.page > 0 ? pages.screenOf(saved.page, saved.loc) : 0;
      const same = at >= first && at <= last;
      if (same && saved.loc) return;
      const place = pages.placeOf(same ? at : first);
      marks.setLoc(place.loc, same ? saved.page : place.page);
    },
    [marks, pages],
  );

  // Resume once both the book and saved state are ready. Nothing is saved before that: the book opens on its first
  // page, and saving that would replace the place about to be read.
  const shownRef = useRef({ first: 1, last: 1 });
  useEffect(() => {
    if (resuming.current || status !== 'ready' || !marks.ready || !pages) return;
    resuming.current = true;
    const { page, loc } = marks.state;
    // A link that names a page (a read-along's part) wins over the saved place. A read-along splits an EPUB by
    // `book.pages`, its sections.
    const again = opened.current;
    opened.current = true;
    const p =
      startPage === undefined || again
        ? page > 0
          ? pages.screenOf(page, loc)
          : 1
        : book.pages === storeRef.current?.chapterCount
          ? pages.screenOfSection(startPage - 1)
          : pages.screenOf(startPage);
    requestAnimationFrame(() => {
      resumed.current = true;
      const { first, last } = shownRef.current;
      if (p >= first && p <= last) savePlace(first, last);
      else goToPage(p);
    });
  }, [status, marks.ready, marks.state, pages, goToPage, startPage, book.pages, savePlace]);

  const onPageChange = useCallback(
    ({ label, page, left, right }: { label: string; page: number; left: number; right: number }) => {
      setSpread({ left, right });
      setPageLabel(label);
      setCurPage(page);
      curPageRef.current = page;
      storeRef.current?.setFocus(page);
      shownRef.current = { first: page, last: Math.max(page, right) };
      if (resumed.current) savePlace(page, shownRef.current.last);
    },
    [savePlace],
  );

  // The bookmarks and notes as this device shows them: on their screens. A caption that is only a page number
  // ("Page 40") follows.
  const shown = useMemo(() => {
    const { bookmarks, notes } = marks.state;
    if (!pages) return { bookmarks: [], notes: [] };
    const numbered = (page: number) => t('page-n', { page, defaultValue: 'Page {{page}}' });
    return {
      bookmarks: bookmarks.map((b) => {
        const page = pages.screenOf(b.page, b.loc);
        return { ...b, page, label: b.label === numbered(b.page) ? numbered(page) : b.label };
      }),
      notes: notes.map((n) => ({ ...n, page: pages.screenOf(n.page, n.loc) })),
    };
  }, [marks.state, pages, t]);
  const addNote = useCallback(
    (page: number, text: string) => {
      const place = pages?.placeOf(page);
      if (place) marks.addNote(place.page, text, undefined, place.loc);
    },
    [marks, pages],
  );

  // P13 reading (L1): the selectable-text view reads one chapter (spine item) at a time.
  const textSource = useMemo<ReaderTextSource | null>(() => {
    const store = storeRef.current;
    if (status !== 'ready' || !store || store.chapterCount === 0) return null;
    return {
      unitLabel: 'chapter',
      count: store.chapterCount,
      current: store.chapterIndexForPage(curPage) + 1,
      unitKey: (n) => `c${n}`,
      load: (n) => store.chapterText(n - 1),
    };
    // `pages` changes with the store behind it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [status, curPage, pages]);

  // Find in book searches the same chapter text. Stable per book so the index survives page turns.
  const findSource = useMemo<FindSource | null>(() => {
    const store = storeRef.current;
    if (status !== 'ready' || !store || store.chapterCount === 0) return null;
    return {
      count: store.chapterCount,
      load: (n) => store.chapterText(n - 1),
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [status, pages]);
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
      goToPage(storeRef.current?.pageForChapter(target.unit - 1) ?? 1);
    },
    [goToPage],
  );

  const bookmarked = shown.bookmarks.some((b) => b.page === curPage);
  const toggleBookmark = useCallback(() => {
    const here = shown.bookmarks.filter((b) => b.page === curPage);
    if (here.length > 0) return here.forEach((b) => marks.removeBookmark(b.id));
    const place = pages?.placeOf(curPage);
    if (!place) return;
    const ch = [...chapters].reverse().find((c) => c.page <= curPage);
    const label = ch
      ? ch.title
      : t('page-n', {
          page: place.page,
          defaultValue: 'Page {{page}}',
        });
    marks.addBookmark(place.page, label, place.loc);
  }, [chapters, curPage, marks, pages, shown, t]);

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

  const setReaderZoom = useCallback((next: number) => {
    setZoom(Math.max(0.8, Math.min(1.5, Math.round(next * 10) / 10)));
  }, []);

  const openDetails = useCallback((trigger: HTMLElement) => {
    detailsTriggerRef.current = trigger;
    setDetailsOpen(true);
  }, []);

  // One set of controls, in a row on a wide screen and folded into the ⋯ menu on a phone, as in BookReader.
  const compact = useMediaQuery('(max-width: 800px)');
  const chapterMenu = (
    <>
      {status === 'ready' && chapters.length > 0 && (
        <ChapterMenu chapters={chapters} curPage={curPage} onJump={goToPage} />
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
          title={ts('panel-title', {
            defaultValue: 'Find in book',
          })}
          aria-label={ts('panel-title', {
            defaultValue: 'Find in book',
          })}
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
          bookmarks={shown.bookmarks}
          notes={shown.notes}
          curPage={curPage}
          onJump={goToPage}
          onRemoveBookmark={marks.removeBookmark}
          onAddNote={addNote}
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
    <>
      {status === 'ready' && (
        <LookMenu kind="epub" look={look} onChange={changeLook} busy={setting} Dropdown={Dropdown} />
      )}
    </>
  );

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
          aria-label={t('back-to-library', {
            defaultValue: 'Back to library',
          })}
          className="lib-reader__btn"
        >
          <ArrowLeft size={17} />
        </Link>
        <button
          type="button"
          className="lib-reader__identity"
          onClick={(event) => openDetails(event.currentTarget)}
          aria-label={t('show-book-details', {
            defaultValue: 'Show book details',
          })}
        >
          <span className="lib-reader__title" title={book.title}>
            {book.title}
          </span>
        </button>
        <div className="lib-reader__actions">
          {!compact && chapterMenu}
          {status === 'ready' && pageLabel && <span className="lib-reader__count">{pageLabel}</span>}
          {status === 'ready' && (
            <button
              type="button"
              className={`lib-reader__btn${bookmarked ? ' is-on' : ''}`}
              onClick={toggleBookmark}
              aria-pressed={bookmarked}
              title={
                bookmarked
                  ? t('remove-bookmark', {
                      defaultValue: 'Remove bookmark',
                    })
                  : t('add-bookmark', {
                      defaultValue: 'Bookmark this page',
                    })
              }
              aria-label={
                bookmarked
                  ? t('remove-bookmark', {
                      defaultValue: 'Remove bookmark',
                    })
                  : t('add-bookmark', {
                      defaultValue: 'Bookmark this page',
                    })
              }
            >
              {bookmarked ? <BookmarkCheck size={16} /> : <Bookmark size={16} />}
            </button>
          )}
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
                  <a href={book.url} download className="lib-reader__row" onClick={close}>
                    <Download size={16} />
                    <span>{t('download-book', { defaultValue: 'Download book' })}</span>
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
              <IconButton
                icon={Info}
                label={t('book-details', {
                  defaultValue: 'Book details',
                })}
                size="icon-sm"
                onClick={(event) => openDetails(event.currentTarget)}
              />
              <button
                type="button"
                className="lib-reader__btn lib-reader__desktop-action"
                onClick={toggleFullscreen}
                aria-label={
                  fullscreen
                    ? t('exit-fullscreen', {
                        defaultValue: 'Exit fullscreen',
                      })
                    : t('enter-fullscreen', {
                        defaultValue: 'Enter fullscreen',
                      })
                }
                title={
                  fullscreen
                    ? t('exit-fullscreen', {
                        defaultValue: 'Exit fullscreen',
                      })
                    : t('enter-fullscreen', {
                        defaultValue: 'Enter fullscreen',
                      })
                }
              >
                {fullscreen ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
              </button>
              <a
                href={book.url}
                download
                className="lib-reader__btn"
                aria-label={t('download-book', {
                  defaultValue: 'Download book',
                })}
              >
                <Download size={16} />
              </a>
            </>
          )}
        </div>
      </header>
      <ContinuedNotice
        page={pages && marks.continuedFrom ? pages.screenOf(marks.continuedFrom.page, marks.continuedFrom.loc) : null}
      />

      <div className="lib-reader__stage">
        {status === 'loading' && <ReaderStagePlaceholder book={book} />}
        {status === 'error' && (
          <div className={cn('lib-reader__status', arrival)} role="alert">
            <span>
              {t('couldnt-open-epub', {
                defaultValue: "Couldn't open this EPUB.",
              })}
            </span>
            <a href={book.url} className="lib-reader__fallback" download>
              {t('download-book', {
                defaultValue: 'Download book',
              })}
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
                blank={lookColors(look).page}
              />
            </div>
            {numPages > 1 && (
              <ScrubBar
                numPages={numPages}
                curPage={curPage}
                bookmarks={shown.bookmarks}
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
        unitLabel="chapter"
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
