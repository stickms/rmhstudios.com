/**
 * /library — The RMH Studios library.
 *
 * A bookshelf of every PDF in the catalog, rendered as interactive 3D books
 * standing on shelves. The shelf is split into a "Curated" section (bundled +
 * admin/official books) and a "Community" section (user uploads). Each book
 * shows its DeepSeek-generated title + description and links to the custom
 * book-flip reader at /library/$slug.
 *
 * Admins can flip on an edit mode to reorder, edit, curate, hide or delete books.
 */

import { Cells } from '@/components/ui/rules';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createFileRoute, Link, useNavigate, useRouter } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { runLiquidOpen, liquidVTName } from '@/lib/view-transition';
import { flyBookOpen } from '@/components/library/book-flight';
import { createServerFn } from '@tanstack/react-start';
import {
  BookOpen,
  Disc3,
  FileText,
  LayoutGrid,
  Highlighter,
  ListVideo,
  Newspaper,
  Upload,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { type TabItem } from '@/components/ui/tabs';
import { PageTabs } from '@/components/feed/PageTabs';
import { SearchField } from '@/components/ui/search-field';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { type LibraryBook } from '@/lib/library/library';
import { listAllBooks } from '@/lib/library/library.server';
import { listAlbums } from '@/lib/albums.server';
import { listCollectionsView, type Viewer } from '@/lib/library/collections.server';
import { listPlaylists } from '@/lib/playlists.server';
import { getRequestSession } from '@/lib/auth-session.server';
import { getAllPosts, type Post } from '@/lib/blog';
import { PlaylistsColumn } from '@/components/feed/PlaylistsColumn';
import { LibraryBlogRow } from '@/components/library/LibraryBlogRow';
import { BookLeaves } from '@/components/library/BookLeaves';
import { ShelfCover } from '@/components/library/ShelfCover';
import { LibraryChallenge } from '@/components/reading/LibraryChallenge';
import { ContinueReading } from '@/components/library/ContinueReading';
import { listContinueReading } from '@/lib/library/reader-sync.server';
import { getGoalProgress } from '@/lib/reading/shelves.server';
import { MyReadingView } from '@/components/reading/MyReadingView';
import { parseReadingTab, type ReadingTab } from '@/lib/reading/tabs';
import { LibraryRevealProvider, useReveal } from '@/components/library/LibraryReveal';
import { PageLayout } from '@/components/feed/PageLayout';
import { AdSlot } from '@/components/ads/AdSlot';
import { useSession } from '@/components/Providers';
import { useReducedMotion } from '@/hooks/useReducedMotion';
import { suppressNextScrollReset } from '@/hooks/useScrollRestoration';
import { UploadModal } from '@/components/library/UploadModal';
import { BookContextMenu, LibraryEditModal } from '@/components/library/LibraryEditControls';
import { useContextMenu } from '@/components/library/LibraryContextMenu';
import { LibraryCollections } from '@/components/library/LibraryCollections';
import { LibraryAlbums } from '@/components/library/LibraryAlbums';
import { BlurImage } from '@/components/ui/BlurImage';
import { VibeStyles } from '@/components/rmhvibe/VibeStyles';
import { LibraryStyles } from '@/components/library/LibraryStyles';
import type { CollectionView } from '@/lib/library/collections';
import { api } from '@/lib/contract/client';
import { listLibraryCollectionsApi } from '@/lib/library/collections.contract';
import {
  adminLibraryListApi,
  adminLibraryReorderApi,
} from '@/lib/library/admin-library.contract';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { orFallback } from '@/lib/errors/settle';

const fetchBooks = createServerFn({ method: 'GET' }).handler(async () => ({
  books: await listAllBooks(),
}));

// Albums and collections are both seeded from the loader (not fetched on mount)
// so they're present at first paint and the entrance animation can flow
// blog → albums → collections → books in true document order (the LibraryReveal
// observer sorts by on-screen position, so this follows the JSX order below)
// instead of popping in late.
const fetchCollections = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  const viewer: Viewer = session
    ? { id: session.user.id, isAdmin: Boolean((session.user as { isAdmin?: boolean }).isAdmin) }
    : null;
  return { collections: await listCollectionsView(viewer) };
});

// Blog posts now lead the library page (the former /blog page is merged in here).
// getAllPosts already returns newest-first, so the row reads most-recent-on-left.
const fetchBlogPosts = createServerFn({ method: 'GET' }).handler(async () => ({
  posts: (await getAllPosts(['title', 'date', 'slug', 'description', 'tags'])) as Partial<Post>[],
}));

const fetchAlbums = createServerFn({ method: 'GET' }).handler(async () => ({
  albums: await listAlbums(),
}));

// The former standalone /playlists page is folded into the library as the
// "Playlists" section (RMHTube video playlists). Signed-out visitors get null
// (the section shows a sign-in prompt), mirroring the old page's behavior.
const fetchPlaylists = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  if (!session) return { playlists: null };
  return { playlists: await listPlaylists(session.user.id) };
});

// The signed-in member's own rows at the top of the page: "Continue reading" and the reading challenge. Both ride the
// loader (one round trip, the same session lookup the playlists use) and seed React Query, so they are in the server
// render in page order, the shelf first. They used to be fetched after hydration: the shelf by its own query, and the
// challenge only once the browser went idle (up to 2 s), then its lazy chunk, then its own fetch. The shelf drew nothing
// until its data landed, so the challenge's placeholder painted first and the shelf then pushed it down.
const fetchReadingRows = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  if (!session) return { reading: null };
  const year = new Date().getUTCFullYear();
  const [books, goal] = await Promise.all([
    listContinueReading(session.user.id),
    getGoalProgress(session.user.id, year),
  ]);
  return { reading: { books, goal, year } };
});

// The library grew past a comfortable single scroll (reads + albums +
// books with their collections + playlists). A sticky category navigator filters to one
// section; the active category is mirrored into `?view=` so deep links (e.g.
// the /playlists redirect → /library?view=playlists) land on the right section.
// The section used to be "Music" (`?view=music`), named for the retired
// listening-party app; that old link still lands on the playlists.
// `reading` is "My reading" (highlights, shelves, the reading challenge), which
// was the standalone /reading page; it is the reader's own, so "Everything"
// leaves it out, and its sub-tab rides along as `&tab=`.
const LIBRARY_VIEWS = ['all', 'reads', 'albums', 'books', 'playlists', 'reading'] as const;
type LibraryView = (typeof LIBRARY_VIEWS)[number];

// useLayoutEffect warns during SSR; the scroll settle below only ever has work
// to do after a client-side tab press, so useEffect is an identical no-op there.
const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export const Route = createFileRoute('/_site/library/')({
  head: () => ({
    meta: buildMeta({
      title: 'Library | RMH Studios',
      description:
        'Browse and read the RMH Studios library — a shelf of documents, theses, and plans.',
      path: '/library',
    }),
    links: [buildCanonical('/library')],
  }),
  validateSearch: (
    search: Record<string, unknown>,
  ): { view?: LibraryView; tab?: ReadingTab } => {
    // Retired names: `music` became the playlists; `collections` now lives at the top of Books.
    const view =
      search.view === 'music'
        ? 'playlists'
        : search.view === 'collections'
          ? 'books'
          : search.view;
    if (!LIBRARY_VIEWS.includes(view as LibraryView)) return {};
    if (view === 'reading' && search.tab !== undefined) {
      return { view: 'reading', tab: parseReadingTab(search.tab) };
    }
    return { view: view as LibraryView };
  },
  // perf audit §4.2: the server fns were awaited sequentially — serial HTTP
  // round trips on client nav / serial DB reads on SSR. They're independent, so
  // run them in parallel.
  loader: async ({ context }) => {
    const [books, blog, collections, albums, playlists, rows] = await Promise.all([
      fetchBooks(),
      fetchBlogPosts(),
      fetchCollections(),
      fetchAlbums(),
      fetchPlaylists(),
      // A failure here must not cost the page: the two rows then fetch for themselves after hydration.
      orFallback(fetchReadingRows(), { reading: null }, { source: 'route:library-reading' }),
    ]);
    if (rows.reading) {
      // Imported here, not at the top: the loader stays in the route tree every page loads, and these modules (the
      // reading client above all) would otherwise ride the critical path of every route, not just this one.
      const [{ continueReadingQuery }, { goalKey }] = await Promise.all([
        import('@/lib/library/reader-sync.queries'),
        import('@/lib/reading/client'),
      ]);
      const { books: continueBooks, goal, year } = rows.reading;
      context.queryClient.setQueryData(continueReadingQuery().queryKey, { books: continueBooks });
      context.queryClient.setQueryData(goalKey(year), { goal });
    }
    return { ...books, ...blog, ...collections, ...albums, ...playlists };
  },
  component: Library,
});

function Library() {
  const { t } = useTranslation('library');
  const {
    books: initialBooks,
    posts: blogPosts,
    collections: initialCollections,
    albums,
    playlists,
  } = Route.useLoaderData();
  const { view: routeView = 'all', tab: readingTab = 'highlights' } = Route.useSearch();
  const navigate = useNavigate();
  const [view, setActiveView] = useState<LibraryView>(routeView);
  const [hasFiltered, setHasFiltered] = useState(false);
  const reducedMotion = useReducedMotion();
  useEffect(() => setActiveView(routeView), [routeView]);

  // Switching category swaps whole sections out of the document, so the page can
  // get much shorter than it was — and a shorter page means the browser clamps
  // the scroll offset, which reads as the library snapping back to the top. The
  // pin below freezes the old height across the swap so nothing moves on its
  // own; the settle effect then either leaves the scroll exactly where it was
  // (the new view is tall enough) or glides up to the new bottom.
  const playgroundRef = useRef<HTMLDivElement | null>(null);
  const pendingScrollTop = useRef<number | null>(null);
  const releasePin = useRef<(() => void) | null>(null);

  const setView = (next: LibraryView) => {
    if (next === view) return;
    // Any settle still running belongs to the previous press — retire it before
    // this one takes over so the two can't fight over the pin.
    releasePin.current?.();
    const ground = playgroundRef.current;
    if (ground) ground.style.minHeight = `${ground.offsetHeight}px`;
    pendingScrollTop.current = window.scrollY || document.documentElement.scrollTop;
    setHasFiltered(true);
    setActiveView(next);
    // The URL only mirrors the filter — nobody is going anywhere, so claim this
    // href change before it lands (`resetScroll: false` covers the router; the
    // shared scroller needs telling separately).
    suppressNextScrollReset('/library');
    // Fire-and-forget: the filter is already applied locally, so a transient
    // history-sync failure must not break the interaction.
    void navigate({
      to: '/library',
      search: next === 'all' ? {} : { view: next },
      replace: true,
      resetScroll: false,
    }).catch(() => {});
  };

  useIsoLayoutEffect(() => {
    const from = pendingScrollTop.current;
    if (from === null) return;
    pendingScrollTop.current = null;

    const ground = playgroundRef.current;
    const scrollLeft = window.scrollX;
    // The new view is committed but the pin still holds the old height, so the
    // scroll offset is untouched. Drop the pin for one measurement to learn how
    // far the page can actually scroll now, then put it straight back.
    const pinned = ground?.style.minHeight ?? '';
    if (ground) ground.style.minHeight = '';
    const bottom = Math.max(0, document.documentElement.scrollHeight - window.innerHeight);
    if (ground) ground.style.minHeight = pinned;

    const unpin = () => {
      if (ground) ground.style.removeProperty('min-height');
    };

    // `behavior: 'instant'` is load-bearing: `html { scroll-behavior: smooth }`
    // is global, so a bare `scrollTo(x, y)` here would ANIMATE the hold — the
    // page would visibly slide back to where it already was.
    const hold = () => window.scrollTo({ left: scrollLeft, top: from, behavior: 'instant' });

    // Enough room below: stay put. Two bounded one-shots cover anything that
    // nudges the offset as the navigation commits (rather than a running
    // animation-frame loop); with the reset suppressed they are usually no-ops.
    if (from <= bottom) {
      hold();
      const timers = [window.setTimeout(hold, 0), window.setTimeout(hold, 50)];
      const done = () => {
        timers.forEach(window.clearTimeout);
        unpin();
        releasePin.current = null;
      };
      releasePin.current = done;
      return () => {
        timers.forEach(window.clearTimeout);
        unpin();
      };
    }

    // Not enough room below: the scroll has to move, so move it deliberately —
    // hold the old offset, then glide to the new bottom from there.
    hold();
    if (reducedMotion) {
      window.scrollTo({ left: scrollLeft, top: bottom, behavior: 'instant' });
      unpin();
      return;
    }

    // The pin outlives the animation — released early, the document collapses
    // mid-glide and the browser jumps the rest of the way, which is the exact
    // snap this is here to avoid.
    let settled = false;
    const finish = () => {
      if (settled) return;
      settled = true;
      window.removeEventListener('scrollend', onScrollEnd);
      window.clearTimeout(fallback);
      unpin();
      releasePin.current = null;
    };
    // Only the glide's OWN end may release the pin. `hold()` above is itself a
    // scroll and fires its own `scrollend`; taking that one at face value
    // unpinned the page before the glide had started. The timeout is the
    // fallback for browsers without `scrollend` and for a glide the user
    // interrupts partway.
    const onScrollEnd = () => {
      if (Math.abs(window.scrollY - bottom) <= 2) finish();
    };
    const fallback = window.setTimeout(finish, 900);
    const frame = requestAnimationFrame(() => {
      window.addEventListener('scrollend', onScrollEnd);
      window.scrollTo({ left: scrollLeft, top: bottom, behavior: 'smooth' });
    });
    releasePin.current = () => {
      cancelAnimationFrame(frame);
      finish();
    };
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('scrollend', onScrollEnd);
      window.clearTimeout(fallback);
      unpin();
    };
  }, [view, reducedMotion]);

  // A section renders when we're on "All" or on its own category.
  const shows = (id: LibraryView) => view === id || (view === 'all' && id !== 'reading');
  const session = useSession();
  const sessionUser = session.data?.user as
    { isAdmin?: boolean; handle?: string | null } | undefined;
  const isAdmin = Boolean(sessionUser?.isAdmin);
  const myHandle = sessionUser?.handle ?? null;
  const [books, setBooks] = useState<LibraryBook[]>(initialBooks);
  const [collections, setCollections] = useState<CollectionView[]>(initialCollections);
  const [query, setQuery] = useState('');
  const [uploadOpen, setUploadOpen] = useState(false);
  const [editing, setEditing] = useState<LibraryBook | null>(null);

  // Admins load the full list (including hidden books) so they can manage
  // everything via the per-item right-click menu; everyone else mirrors the
  // public loader data.
  const refresh = useMemo(
    () => async () => {
      if (isAdmin) {
        const data = await orFallback(api(adminLibraryListApi), null, { source: 'route:library-admin' });
        if (data?.books) {
          setBooks(data.books);
          return;
        }
      }
      const data = await orFallback(fetchBooks(), null, { source: 'route:library-books' });
      if (data?.books) setBooks(data.books);
    },
    [isAdmin],
  );

  // Admins pull the full (incl. hidden) catalog on load so management works
  // anywhere; non-admins keep the loader's public list.
  useEffect(() => {
    if (isAdmin) void refresh();
  }, [isAdmin, refresh]);

  // Collections are owned here (not inside LibraryCollections) so the main shelf
  // can hide books that already live in a collection, and stay in sync after edits.
  const refreshCollections = useMemo(
    () => async () => {
      const data = await orFallback(api(listLibraryCollectionsApi, { retries: 0 }), null, {
        source: 'route:library-collections',
      });
      if (data?.collections) setCollections(data.collections);
    },
    [],
  );

  // Slugs already shown inside a collection — don't repeat them in the main list.
  const collectedSlugs = useMemo(
    () => new Set(collections.flatMap((c) => c.books.map((b) => b.slug))),
    [collections],
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return books.filter((b) => {
      if (collectedSlugs.has(b.slug)) return false;
      if (!q) return true;
      return b.title.toLowerCase().includes(q) || b.description.toLowerCase().includes(q);
    });
  }, [books, query, collectedSlugs]);

  // Sections render in manual order (position), title as a stable tiebreak — so
  // admin reordering (arrows + drag) actually takes effect.
  const byOrder = (a: LibraryBook, b: LibraryBook) =>
    (a.position ?? 0) - (b.position ?? 0) || a.title.localeCompare(b.title);
  const curated = useMemo(() => filtered.filter((b) => b.curated).sort(byOrder), [filtered]);
  const community = useMemo(() => filtered.filter((b) => !b.curated).sort(byOrder), [filtered]);

  // Persist a new order: positions become each managed id's index across both
  // sections (curated first). Applied optimistically so the move feels instant.
  async function applyOrder(orderedIds: string[]) {
    const pos = new Map(orderedIds.map((id, i) => [id, i]));
    setBooks((prev) =>
      prev.map((b) => (b.id && pos.has(b.id) ? { ...b, position: pos.get(b.id) } : b)),
    );
    const ok = await api(adminLibraryReorderApi, { body: { ids: orderedIds } }).then(
      () => true,
      () => false,
    );
    if (!ok) void refresh(); // resync on failure
  }

  // Build the combined id order after replacing `section` with `nextManaged`.
  function commitOrder(section: LibraryBook[], nextManaged: LibraryBook[]) {
    const isCurated = section === curated;
    const curatedIds = (isCurated ? nextManaged : curated).filter((b) => b.id).map((b) => b.id!);
    const communityIds = (isCurated ? community : nextManaged)
      .filter((b) => b.id)
      .map((b) => b.id!);
    void applyOrder([...curatedIds, ...communityIds]);
  }

  // Arrow reorder (keyboard-accessible).
  function move(section: LibraryBook[], book: LibraryBook, dir: -1 | 1) {
    const managed = section.filter((b) => b.id);
    const idx = managed.findIndex((b) => b.id === book.id);
    const swapWith = idx + dir;
    if (idx < 0 || swapWith < 0 || swapWith >= managed.length) return;
    const next = [...managed];
    [next[idx], next[swapWith]] = [next[swapWith], next[idx]];
    commitOrder(section, next);
  }

  // Drag-and-drop reorder: move `draggedId` to where `targetId` sits.
  function reorderWithin(section: LibraryBook[], draggedId: string, targetId: string) {
    const managed = section.filter((b) => b.id);
    const from = managed.findIndex((b) => b.id === draggedId);
    const to = managed.findIndex((b) => b.id === targetId);
    if (from < 0 || to < 0 || from === to) return;
    const next = [...managed];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved);
    commitOrder(section, next);
  }

  return (
    <>
      <VibeStyles />
      <LibraryStyles />
      <PageLayout
        title={t('library-heading', { defaultValue: 'Library' })}
        description={t('archive-description', {
          defaultValue:
            'Books, photo albums, essays, playlists, field notes, and strange ideas—floating together in one playful archive.',
        })}
        headerRight={
          // The page's one control, in the shared header's action slot. It used to
          // sit in a bespoke `.lib-head` bar above a full-width hero slab; the bar
          // and the hero are gone so this page opens exactly like every other one.
          // The playground, the explorer and the shelves below are untouched.
          //
          // The shared `Button`, labelled at every width. It was a bespoke
          // `.lib-upload__open` pill whose label collapsed below 640px, which left
          // an unlabelled upload glyph alone on its own row under the lede.
          session.data ? (
            <Button variant="default" size="sm" onClick={() => setUploadOpen(true)}>
              <Upload className="size-4" aria-hidden="true" />
              {t('upload-button', { defaultValue: 'Add a book' })}
            </Button>
          ) : undefined
        }
      >
        <div
          className="vibe-screen lib lib--glass-playground"

         
        >
          {/* The strip sits OUTSIDE `.lib-playground`. The playground is the 3D
              stage for the shelf — it owns the perspective, the orbit handlers and
              its own `--lib-gutter` inset — and page chrome inside it inherited
              that inset, which is what still left this strip 710px wide against
              everyone else's 766px after the explorer card was gone. */}
          {/* Tabs, then the field — the shared order every tabbed page uses
                  (`PageTabs`). This was a single `.lib-explorer` glass card that
                  held the search ABOVE the strip and gave both its own padding,
                  which is why the library's strip was 694px wide where its
                  neighbours' were 766px and why its search sat where their tabs
                  did. The category counts still ride on the tabs themselves. */}
          <PageTabs
            tabs={
              [
                {
                  id: 'all',
                  label: t('cat-all', { defaultValue: 'Everything' }),
                  icon: LayoutGrid,
                },
                {
                  id: 'books',
                  label: t('cat-books', { defaultValue: 'Books' }),
                  icon: BookOpen,
                },
                {
                  id: 'albums',
                  label: t('cat-albums', { defaultValue: 'Albums' }),
                  icon: Disc3,
                },
                {
                  id: 'playlists',
                  label: t('cat-playlists', { defaultValue: 'Playlists' }),
                  icon: ListVideo,
                },
                {
                  id: 'reads',
                  label: t('cat-reads', { defaultValue: 'Reads' }),
                  icon: Newspaper,
                },
                {
                  id: 'reading',
                  label: t('cat-reading', { defaultValue: 'My reading' }),
                  icon: Highlighter,
                },
              ] as TabItem[]
            }
            value={view}
            onChange={(next) => setView(next as LibraryView)}
            aria-label={t('sections-label', { defaultValue: 'Library sections' })}
            search={
              view === 'reading' ? undefined : (
              <SearchField
                value={query}
                onValueChange={setQuery}
                aria-label={t('search-label', { defaultValue: 'Search the library' })}
                placeholder={t('search-placeholder', {
                  defaultValue: 'Search books, albums, playlists, and reads…',
                })}
              />
              )
            }
          />

          {shows('books') ? <ContinueReading /> : null}

          {shows('books') ? <LibraryChallenge /> : null}

          {shows('reading') ? <MyReadingView tab={readingTab} /> : null}

          <div className="lib-playground" data-library-layout="shelves" ref={playgroundRef}>
            <LibraryRevealProvider instant={hasFiltered}>
              {shows('reads') && <LibraryBlogRow posts={blogPosts} query={query} />}

              {shows('albums') && <LibraryAlbums albums={albums} query={query} isAdmin={isAdmin} />}

              {shows('books') && (
                <LibraryCollections
                  books={books}
                  collections={collections}
                  onChanged={refreshCollections}
                  isAdmin={isAdmin}
                  myHandle={myHandle}
                  canCreate={Boolean(session.data)}
                  query={query}
                />
              )}

              {shows('playlists') && (
                <section className="lib__section lib__section--catalog lib__section--playlists relative lib-section-shell rule-section">
                  <div className="lib__section-head">
                    <h2 className="lib__section-title">
                      {t('section-playlists', { defaultValue: 'Playlists' })}
                    </h2>
                    {playlists && (
                      <span className="lib__section-count">
                        {t('playlist-count', {
                          count: playlists.length,
                          defaultValue_one: '{{count}} playlist', defaultValue: '{{count}} playlists',
                        })}
                      </span>
                    )}
                  </div>
                  <PlaylistsColumn initialData={{ playlists }} embedded searchQuery={query} />
                </section>
              )}

              {shows('books') &&
                (filtered.length === 0 ? (
                  // Canonical EmptyState, and state-aware copy: the bare
                  // "No books match that search." line claimed a search was
                  // responsible even when the field was untouched. (The playlists
                  // section on this same page already used EmptyState.)
                  // Under its own Books heading, as every shelf is, so it does not read as the end of the Playlists
                  // section above it.
                  <section className="lib__section lib__section--catalog relative lib-section-shell rule-section">
                    <div className="lib__section-head">
                      <h2 className="lib__section-title">{t('cat-books', { defaultValue: 'Books' })}</h2>
                    </div>
                    <EmptyState
                      icon={BookOpen}
                      title={
                        query
                          ? t('no-results', { defaultValue: 'No books match that search.' })
                          : t('no-books-title', { defaultValue: 'No books here yet' })
                      }
                      description={
                        query
                          ? t('no-results-hint', {
                              defaultValue: 'Try a different title, author, or subject.',
                            })
                          : t('no-books-hint', {
                              defaultValue: 'Books added to the library will show up here.',
                            })
                      }
                      action={
                        query ? (
                          <Button variant="default" onClick={() => setQuery('')}>
                            {t('clear-search', { defaultValue: 'Clear search' })}
                          </Button>
                        ) : undefined
                      }
                    />
                  </section>
                ) : (
                  <>
                    <Section
                      title={t('section-curated', { defaultValue: 'Curated' })}
                      books={curated}
                      isAdmin={isAdmin}
                      onEdit={setEditing}
                      onMove={(book, dir) => move(curated, book, dir)}
                      onReorder={(draggedId, targetId) =>
                        reorderWithin(curated, draggedId, targetId)
                      }
                      onChanged={refresh}
                    />
                    <Section
                      title={t('section-community', { defaultValue: 'Community uploads' })}
                      books={community}
                      isAdmin={isAdmin}
                      onEdit={setEditing}
                      onMove={(book, dir) => move(community, book, dir)}
                      onReorder={(draggedId, targetId) =>
                        reorderWithin(community, draggedId, targetId)
                      }
                      onChanged={refresh}
                      showAttribution
                    />
                  </>
                ))}
            </LibraryRevealProvider>
          </div>
        </div>
        {/* After the last row of the archive. Renders nothing for members, for
            anyone who hasn't answered the cookie banner, and when no publisher id
            is configured — see lib/ads/adsense.ts. */}
        <AdSlot placement="index-footer" className="mt-(--site-section-gap)" />
        {uploadOpen && (
          <UploadModal
            isAdmin={isAdmin}
            onClose={() => setUploadOpen(false)}
            onUploaded={refresh}
          />
        )}
        {editing && (
          <LibraryEditModal book={editing} onClose={() => setEditing(null)} onSaved={refresh} />
        )}
      </PageLayout>
    </>
  );
}

type BookDnd = {
  draggable: boolean;
  dragging: boolean;
  dragOver: boolean;
  onDragStart: () => void;
  onDragEnter: () => void;
  onDragOver: (e: React.DragEvent) => void;
  onDragLeave: () => void;
  onDrop: (e: React.DragEvent) => void;
  onDragEnd: () => void;
};

function Section({
  title,
  books,
  isAdmin,
  onEdit,
  onMove,
  onReorder,
  onChanged,
  showAttribution,
}: {
  title: string;
  books: LibraryBook[];
  isAdmin: boolean;
  onEdit: (book: LibraryBook) => void;
  onMove: (book: LibraryBook, dir: -1 | 1) => void;
  onReorder: (draggedId: string, targetId: string) => void;
  onChanged: () => void;
  showAttribution?: boolean;
}) {
  const { t } = useTranslation('library');
  const [dragId, setDragId] = useState<string | null>(null);
  const [overId, setOverId] = useState<string | null>(null);

  if (books.length === 0) return null;
  const managed = books.filter((b) => b.id);

  const dndFor = (book: LibraryBook): BookDnd | undefined =>
    isAdmin && book.id
      ? {
          draggable: true,
          dragging: dragId === book.id,
          dragOver: overId === book.id && dragId !== book.id,
          onDragStart: () => setDragId(book.id!),
          onDragEnter: () => setOverId(book.id!),
          onDragOver: (e) => e.preventDefault(), // allow drop
          onDragLeave: () => setOverId((prev) => (prev === book.id ? null : prev)),
          onDrop: (e) => {
            e.preventDefault();
            if (dragId && dragId !== book.id) onReorder(dragId, book.id!);
            setDragId(null);
            setOverId(null);
          },
          onDragEnd: () => {
            setDragId(null);
            setOverId(null);
          },
        }
      : undefined;

  return (
    <section className="lib__section lib__section--catalog relative lib-section-shell rule-section">
      <div className="lib__section-head">
        <h2 className="lib__section-title">{title}</h2>
        <span className="lib__section-count">
          {t('book-count', { count: books.length, defaultValue_one: '{{count}} book', defaultValue: '{{count}} books' })}
        </span>
      </div>
      <Cells columns={3} className="lib-cells">
        {books.map((book) => {
          const managedIdx = managed.findIndex((b) => b.id === book.id);
          return (
            <BookSpine
              key={book.id ?? book.slug}
              book={book}
              isAdmin={isAdmin}
              showAttribution={showAttribution}
              canMoveUp={managedIdx > 0}
              canMoveDown={managedIdx >= 0 && managedIdx < managed.length - 1}
              onMove={(dir) => onMove(book, dir)}
              onEdit={() => onEdit(book)}
              onChanged={onChanged}
              dnd={dndFor(book)}
            />
          );
        })}
      </Cells>
    </section>
  );
}

function BookSpine({
  book,
  isAdmin,
  showAttribution,
  canMoveUp,
  canMoveDown,
  onMove,
  onEdit,
  onChanged,
  dnd,
  ...rest
}: {
  'data-last-row'?: string;
  book: LibraryBook;
  isAdmin: boolean;
  showAttribution?: boolean;
  canMoveUp: boolean;
  canMoveDown: boolean;
  onMove: (dir: -1 | 1) => void;
  onEdit: () => void;
  onChanged: () => void;
  dnd?: BookDnd;
}) { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('library');
  const revealRef = useReveal();
  const menu = useContextMenu();
  const navigate = useNavigate();
  const router = useRouter();
  const style = {
    '--book-hue': String(book.hue),
  } as React.CSSProperties;

  const uploader = book.uploadedBy?.handle
    ? `@${book.uploadedBy.handle}`
    : (book.uploadedBy?.name ?? null);
  const date = book.createdAt ? fmt.date(new Date(book.createdAt)) : null;

  const wrapClass = [
    'lib-book__wrap',
    'lib-volume',
    'lib-reveal',
    book.hidden ? 'is-hidden-book' : '',
    dnd?.draggable ? 'is-draggable' : '',
    dnd?.dragging ? 'is-dragging' : '',
    dnd?.dragOver ? 'is-drag-over' : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <li
      {...rest}
      ref={revealRef}
      className={wrapClass}
      draggable={dnd?.draggable}
      onDragStart={dnd?.onDragStart}
      onDragEnter={dnd?.onDragEnter}
      onDragOver={dnd?.onDragOver}
      onDragLeave={dnd?.onDragLeave}
      onDrop={dnd?.onDrop}
      onDragEnd={dnd?.onDragEnd}
      onContextMenu={isAdmin ? menu.openAt : undefined}
    >
      <Link
        to="/library/$slug"
        params={{ slug: book.slug }}
        className="lib-book"
        style={style}
        draggable={dnd?.draggable ? false : undefined}
        // §5.48: the book cover liquidly expands into the reader's hero stage.
        // Name set only at click time (tag the cover child).
        onClick={(e) => {
          if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
          e.preventDefault();
          const cover = e.currentTarget.querySelector('.lib-book__cover') as HTMLElement | null;
          const open = () => navigate({ to: '/library/$slug', params: { slug: book.slug } } as never);
          // The book flies off the shelf and opens into the reader (book-flight.ts), the route changing underneath
          // it. Under Still the cover morphs into the reader as before.
          // The flight IS this navigation's transition, so the router's own (the orbit turn) stands down: its snapshot
          // of the column would be drawn over the flight.
          const flyTo = () =>
            navigate({ to: '/library/$slug', params: { slug: book.slug }, viewTransition: false } as never);
          if (cover && flyBookOpen(cover, flyTo)) {
            void orFallback(router.preloadRoute({ to: '/library/$slug', params: { slug: book.slug } } as never), undefined, {
              source: 'library.book-flight.preload',
            });
            return;
          }
          runLiquidOpen(cover, liquidVTName('book', book.slug), open);
        }}
        aria-label={t('open-book', { title: book.title, defaultValue: 'Open {{title}}' })}
      >
        <div className="lib-book__3d">
          <div className={`lib-book__cover ${book.coverUrl ? 'has-cover' : ''}`}>
            <span className="lib-book__edge" aria-hidden="true" />
            <BookLeaves />
            {book.coverUrl ? (
              <ShelfCover
                src={book.coverUrl}
                alt=""
                fit="cover"
                width={380}
                sizes="(max-width: 560px) 148px, 184px"
                // Lazy images inside the cover's preserve-3d / will-change layer never
                // intersect on iOS Safari, so mobile covers stayed blank.
                loading="eager"
                className="absolute inset-0 z-0 h-full w-full rounded-[3px_6px_6px_3px]"
                imgClassName="h-full w-full object-top"
              />
            ) : (
              <span className="lib-book__title">{book.title}</span>
            )}
            {!book.coverUrl && <span className="lib-book__mark">RMH</span>}
            {book.reported && isAdmin && (
              <span
                className="lib-book__reported"
                title={t('reported', { defaultValue: 'Reported' })}
              >
                !
              </span>
            )}
          </div>
        </div>
        <div className="lib-book__meta">
          <div className="lib-book__facts">
            <span>
              <FileText size={12} aria-hidden="true" />
              {book.pages > 0
                ? t('page-count', { count: book.pages, defaultValue_one: '{{count}} page', defaultValue: '{{count}} pages' })
                : book.format.toUpperCase()}
            </span>
            <span>{book.format.toUpperCase()}</span>
          </div>
          <p className="lib-book__name">{book.title}</p>
          <p className={`lib-book__description${book.description ? '' : ' is-muted'}`}>
            {book.description ||
              t('book-description-fallback', {
                defaultValue: 'Open this volume to explore the full document.',
              })}
          </p>
          {showAttribution && (uploader || date) && (
            <p className="lib-book__by">
              {uploader && <span>{uploader}</span>}
              {uploader && date && <span aria-hidden="true"> · </span>}
              {date && <span>{date}</span>}
            </p>
          )}
        </div>
      </Link>
      {isAdmin && (
        <BookContextMenu
          book={book}
          pos={menu.pos}
          onClose={menu.close}
          canMoveUp={canMoveUp}
          canMoveDown={canMoveDown}
          onMove={onMove}
          onEdit={onEdit}
          onChanged={onChanged}
        />
      )}
    </li>
  );
}
