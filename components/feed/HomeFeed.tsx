import { Fragment, lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Await } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useFeedStore } from '@/stores/feedStore';
import { useFeedSSE } from '@/hooks/useFeedSSE';
import { useCaughtUpMarker, type CaughtUp } from '@/hooks/useCaughtUpMarker';
import { useSession } from '@/components/Providers';
import { usePreloadedSitewideAnnouncement } from '@/hooks/useSitewideAnnouncement';
import { ArrivalSuspense, useArrival, useArrivingKeys, useSuspenseArrival } from '@/components/ui/arrive';
import { useIdleReady } from '@/hooks/useIdleReady';
import { FeedRowSkeleton } from './FeedRowSkeleton';
import { Spine } from '@/components/ui/spine';
import { cn } from '@/lib/utils';
import { Tabs } from '@/components/ui/tabs';
import { useDeferOnNavigate } from '@/components/ui/defer-on-navigate';
import { QotdCardLazy } from '@/components/posts-plus/QotdCardLazy';
import type { FeedItem } from '@/lib/feed-types';
import type { SitewideAnnouncementResponse } from '@/lib/sitewide-announcement';
import { CaughtUpDivider, FeedEnd, FeedState, VisitLine } from './CaughtUpDivider';
import { isRelease, releaseDensity, ReleaseShelf } from './FeedRelease';
import { FeedRow } from './FeedRow';
import { HomeComposer } from './HomeComposer';
import { ResumeRail } from './ResumeRail';
import { SitewideAnnouncementRow } from './SitewideAnnouncementRow';
import { HomeHero } from '@/components/home/HomeHero';
import { HomeStations } from '@/components/home/HomeStations';
import { HomeUpdatesCard } from '@/components/home/HomeUpdates';
import type { HomeUpdates } from '@/lib/home-updates';
import { useSpotlight } from '@/components/home/use-spotlight';

/** The server-streamed first page (For You / all), resolved via <Await>. */
export interface InitialFeed {
  items: FeedItem[];
  nextCursor: string | null;
  hasMore: boolean;
  /** Viewer's muted words, so the client primes its live-SSE filter with no separate request. */
  mutedWords?: string[];
  /**
   * The sitewide announcement as the viewer's own query would answer it, preloaded with this page so the row heading the
   * feed lands with the posts and the popup needs no request. Absent when it was not ready in time (it never delays the
   * page); the query then fetches it.
   */
  announcementState?: SitewideAnnouncementResponse | undefined;
}

/** The trending chips under the composer (below 1280px, where the margin is folded away): after idle, off the entry. */
const TrendingChips = lazy(() => import('./TrendingChips'));

/** X4: the question-of-the-day card follows a random number of posts, between these two, never first. */
const QOTD_AFTER_MIN = 4;
const QOTD_AFTER_MAX = 12;
/**
 * Rows built inside a page switch's own commit; the rest of the page of results follows in a time-sliced transition
 * (`useDeferOnNavigate`). Four covers the first screen at every width, so nothing the reader can see arrives late.
 */
const FIRST_SCREEN_ENTRIES = 4;
/** What FeedBody is handed when the store already has the timeline (see HomeFeed). */
const NO_STREAMED_PAGE: InitialFeed = { items: [], nextCursor: null, hasMore: false };

/**
 * Should this render show the server-streamed first page instead of the store?
 *
 * The store is seeded from the streamed page by an effect, and effects never run during SSR. Reading the store alone
 * therefore put the SKELETON in the server HTML on every cold load of `/`, so the real posts appeared only once the entry
 * bundle had downloaded, parsed and hydrated. Preferring the streamed page while the store is still pristine puts the
 * first page of posts in the SSR markup, which is the entire point of streaming it.
 *
 * The surface guard is load-bearing, not defensive. `setFilter`/`setSearch` (stores/feedStore.ts) both reset to
 * `items: []` + `initialized: false` before they fetch, which re-satisfies "pristine store" on a surface the streamed
 * For-You page does not describe, so without the `filter`/`search` check, asking for a filtered or searched feed would
 * flash the old For-You posts back up.
 *
 * Exported for `lib/__tests__/feed-first-paint.test.ts`: the SSR win and that flash are both invisible in a unit render of
 * the component, so the predicate is pinned directly.
 */
export function shouldUseStreamedPage({
  initialized,
  storeCount,
  filter,
  search,
  streamedCount,
}: {
  initialized: boolean;
  storeCount: number;
  filter: string;
  search: string | null;
  streamedCount: number;
}): boolean {
  return !initialized && storeCount === 0 && filter === 'all' && !search && streamedCount > 0;
}

type Entry = { id: string; node: React.ReactNode };

/**
 * The feed's rows in order (Meniscus, spec decision 6). People's posts are rows. A release standing alone between posts
 * is a pool at the density its turn gives it (`releaseDensity`: the first leads). A run of two or more releases in a
 * row is folded into ONE "RMH Studios Presents" shelf, so the studio never fills the screen with a wall of identical tiles;
 * if the run holds the feed's first release, that one still leads and the rest of the run makes the shelf. Today's
 * question follows the `qotdAfter`-th post, the caught-up divider goes before the previous visit's first post.
 */
export function buildEntries(
  items: readonly FeedItem[],
  {
    caughtUpBeforeId,
    divider,
    qotdAfter,
  }: {
    caughtUpBeforeId: string | null;
    divider: () => React.ReactNode;
    qotdAfter: number | null;
  },
): Entry[] {
  const out: Entry[] = [];
  let releases = 0;
  let posts = 0;
  let run: FeedItem[] = [];
  const single = (item: FeedItem) => {
    out.push({ id: item.id, node: <FeedRow item={item} density={releaseDensity(item, releases++)} /> });
  };
  const flush = () => {
    if (run.length === 0) return;
    let rest = run;
    if (releases === 0 && releaseDensity(rest[0], 0) === 'lead') {
      single(rest[0]);
      rest = rest.slice(1);
    }
    if (rest.length === 1) single(rest[0]);
    else if (rest.length > 1) {
      out.push({ id: `shelf:${rest[0].id}`, node: <ReleaseShelf items={rest} /> });
      releases += rest.length;
    }
    run = [];
  };
  for (const item of items) {
    if (isRelease(item)) {
      run.push(item);
      continue;
    }
    flush();
    if (item.id === caughtUpBeforeId) out.push({ id: 'caught-up-divider', node: divider() });
    out.push({ id: item.id, node: <FeedRow item={item} first={out.length === 0} /> });
    posts++;
    // X4: today's question lands a random number of posts down, never first. It mounts after idle, and anything that
    // appears after paint at the top of the feed shoves the column down; this far in, it only moves what is below the
    // fold.
    if (qotdAfter !== null && posts === qotdAfter) out.push({ id: 'qotd-card', node: <QotdCardLazy /> });
  }
  flush();
  return out;
}

/**
 * The live feed. It renders off the shared `feedStore`, so every existing feed behaviour keeps working: the streamed
 * first page hydrates the store, live SSE ticks flow through (`useFeedSSE`), and reaching the end of the loaded set
 * fetches the next page.
 */
function FeedBody({ initial, onCaughtUp }: { initial: InitialFeed; onCaughtUp?: (c: CaughtUp) => void }) {
  const { t } = useTranslation('feed');
  const storeItems = useFeedStore((s) => s.items);
  const loading = useFeedStore((s) => s.loading);
  const error = useFeedStore((s) => s.error);
  const initialized = useFeedStore((s) => s.initialized);
  const filter = useFeedStore((s) => s.filter);
  const search = useFeedStore((s) => s.search);
  const hydrate = useFeedStore((s) => s.hydrate);
  const fetchNextPage = useFeedStore((s) => s.fetchNextPage);
  const retry = useFeedStore((s) => s.retry);
  const storeHasMore = useFeedStore((s) => s.hasMore);
  const seeded = useRef(false);
  const sentinelRef = useRef<HTMLDivElement | null>(null);

  const usingInitial = shouldUseStreamedPage({
    initialized,
    storeCount: storeItems.length,
    filter,
    search,
    streamedCount: initial.items.length,
  });
  const items = usingInitial ? initial.items : storeItems;
  const hasMore = usingInitial ? initial.hasMore : storeHasMore;

  // Live real-time stream (likes, comments, reposts, new posts).
  useFeedSSE();

  // Seed the module-level store from the streamed prefetch exactly once: only when nothing is cached and the store sits
  // on the matching surface (For You, no search). Otherwise fetch client-side.
  useEffect(() => {
    if (seeded.current) return;
    seeded.current = true;
    const s = useFeedStore.getState();
    if (s.items.length > 0) return; // cached from a previous visit: keep it
    if (initial.items.length > 0 && s.filter === 'all' && !s.search) {
      hydrate(initial.items, initial.nextCursor, initial.hasMore, initial.mutedWords);
    } else {
      fetchNextPage();
    }
  }, [initial, hydrate, fetchNextPage]);

  // The preloaded announcement answers the shared query (the popup reads it too), so nothing fetches it again.
  usePreloadedSitewideAnnouncement(initial.announcementState);

  // X7: the "You're all caught up" row goes before the first post from the previous visit. Plain For You home only: a
  // filtered or searched surface has no "new since last time".
  // Signed in only: a signed-out visitor never chose to be remembered, and their visit line would come from an
  // anonymous marker.
  const { data: session } = useSession();
  const caught = useCaughtUpMarker(items, !!session && filter === 'all' && !search);
  const caughtUpBeforeId = caught.beforeId;
  // The head's live line reads the same visit (HomeFeed). Reported after mount only, so SSR and hydration agree.
  useEffect(() => {
    onCaughtUp?.(caught);
  }, [caught, onCaughtUp]);
  // X4 slot only for signed-in members on the plain For You view: signed-out visitors can't answer.
  const showQotd = !!session && filter === 'all' && !search;
  // Chosen after mount so server and client render the same feed; the card itself only mounts after idle anyway.
  const [qotdAfter, setQotdAfter] = useState<number | null>(null);
  useEffect(() => {
    setQotdAfter(QOTD_AFTER_MIN + Math.floor(Math.random() * (QOTD_AFTER_MAX - QOTD_AFTER_MIN + 1)));
  }, []);

  const entries = useMemo<Entry[]>(
    () =>
      buildEntries(items, {
        caughtUpBeforeId,
        divider: () => <CaughtUpDivider since={caught.since} newCount={caught.newCount} />,
        qotdAfter: showQotd ? qotdAfter : null,
      }),
    [items, caughtUpBeforeId, caught.since, caught.newCount, showQotd, qotdAfter],
  );

  // On a page switch, the first screen of the feed is built in the click's own commit and the rest a moment later in a
  // transition React time-slices. Never on first load or back/forward, see `useDeferOnNavigate`.
  const ready = useDeferOnNavigate();
  const shown = ready ? entries : entries.slice(0, FIRST_SCREEN_ENTRIES);

  // Steel M9: posts that land after the skeleton fade in. Streamed into the server HTML after the shell, that is the
  // class `useSuspenseArrival` writes there; fetched here after a tab switch or a cold store, it is `useArrival`. Rows
  // that join a feed already showing (the next page, a live post) fade one by one.
  const streamedArrival = useSuspenseArrival();
  const fetchedArrival = useArrival(entries.length > 0);
  const feedArrival = streamedArrival ?? fetchedArrival;
  const arrived = useArrivingKeys(entries.map((e) => e.id));

  // Infinite scroll: fetch the next page as the sentinel nears the viewport. `fetchNextPage` no-ops when already loading
  // or drained. Not while the feed is still partial: four rows put the sentinel inside its margin and would fetch a
  // second page in the middle of the switch.
  const onEndReached = useCallback(() => {
    const s = useFeedStore.getState();
    if (s.hasMore && !s.loading) void s.fetchNextPage();
  }, []);
  useEffect(() => {
    const sentinel = sentinelRef.current;
    if (!sentinel || !ready || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (hits) => {
        if (hits.some((h) => h.isIntersecting)) onEndReached();
      },
      { root: null, rootMargin: '800px 0px' },
    );
    io.observe(sentinel);
    return () => io.disconnect();
  }, [ready, onEndReached, entries.length]);

  const label = t('feed', { defaultValue: 'Feed' });

  // The announcement and the composer keep their place whatever the posts below them are doing. A tab switch empties
  // the store and refetches; drawing the skeleton as a whole new column then unmounted both and built them again, so
  // the announcement vanished and came back and the composer lost its state (owner, 2026-11-23: "switching between
  // for you/following tab also resets announcements ... and the compose box"). Only the posts area changes.
  let posts: React.ReactNode;
  if (entries.length === 0) {
    if (error && initialized) {
      posts = <FeedState kind="error" onRetry={() => retry()} />;
    } else if (initialized && !loading) {
      // An empty timeline: one ring, one line of guidance and the way to fill it.
      posts = <FeedState kind="empty" following={filter === 'friends'} />;
    } else {
      posts = <FeedSkeletonRows />;
    }
  } else {
    posts = (
      <>
        {/* A virtual item (the question card, the caught-up row) renders its own spine item, or nothing. */}
        {/* The server's class stays through hydration, which renders without the streamed fallback. */}
        <div role="feed" aria-label={label} className={cn('lq-stream', feedArrival)} suppressHydrationWarning>
          {shown.map((entry) =>
            arrived(entry.id) ? (
              <div key={entry.id} className="arrive-group">
                {entry.node}
              </div>
            ) : (
              <Fragment key={entry.id}>{entry.node}</Fragment>
            ),
          )}
        </div>
        {/* The next page, while (and only while) it is on its way: one row in the post's final geometry. */}
        {loading && hasMore && ready ? (
          <div role="status" aria-busy="true" aria-label={t('loading-feed', { defaultValue: 'Loading feed' })}>
            <FeedRowSkeleton lines={2} />
          </div>
        ) : null}
        {!hasMore && ready && !loading && !search ? <FeedEnd /> : null}
        <div ref={sentinelRef} aria-hidden />
        {!ready && <div aria-hidden data-slot="defer-placeholder" style={{ minHeight: '100vh' }} />}
      </>
    );
  }

  return (
    <Spine>
      <HomeComposer />
      {search ? null : <HomeTrending />}
      <ResumeRail />
      {posts}
    </Spine>
  );
}

/** The trending chips, fetched once the page is idle (they share the margin's cached query). */
function HomeTrending() {
  const idle = useIdleReady();
  if (!idle) return null;
  return (
    <Suspense fallback={null}>
      <TrendingChips />
    </Suspense>
  );
}

/**
 * First-load state: still blocks in the shape of the rows, so the real posts land in place. A skeleton is a still
 * `--site-bg-subtle` block (M6): nothing shimmers.
 */
function FeedSkeleton() {
  return (
    <Spine>
      <HomeComposer />
      <FeedSkeletonRows />
    </Spine>
  );
}

/** The skeleton's rows alone: what stands in for the posts while a tab switch refetches them. */
function FeedSkeletonRows() {
  const { t } = useTranslation('feed');
  return (
    <div role="status" aria-busy="true" aria-label={t('loading-feed', { defaultValue: 'Loading feed' })} className="contents">
      {[0, 1, 2, 3].map((i) => (
        <FeedRowSkeleton key={i} lines={i % 2 ? 2 : 3} />
      ))}
    </div>
  );
}

/**
 * Home's body once the first page is known: the hero deck and the Stations row, then the feed under its own
 * heading with the For you / Following tabs (signed in only: signed out there is one feed, and a one-segment control is
 * a pill pretending to be a choice), the composer and the posts.
 */
function HomeBody({ initial, noticeInCard = false }: { initial: InitialFeed; noticeInCard?: boolean }) {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const filter = useFeedStore((s) => s.filter);
  const setFilter = useFeedStore((s) => s.setFilter);
  const prefetchFilter = useFeedStore((s) => s.prefetchFilter);
  const tab = filter === 'friends' ? 'friends' : 'all';
  // The previous visit, as the feed below found it: set after mount, so the server and hydration render no line.
  const [caught, setCaught] = useState<CaughtUp | null>(null);

  const search = useFeedStore((s) => s.search);
  // Streamed into the server HTML after the shell: the class `useSuspenseArrival` writes there (FeedBody has why).
  const streamedArrival = useSuspenseArrival();
  const preloaded = initial.announcementState !== undefined;

  return (
    <>
      {/* The live sitewide announcement is an item of the "What's new" card above when the card is there
          (`noticeInCard`). Without the card (its read missed the loader's grace) it heads the streamed part as before,
          under the hero and the Stations row (which do not wait for the feed: HomeFeed). Not in a search. One the
          first page went without (the loader's grace ran out) is fetched after hydration in the same place. */}
      {search || noticeInCard ? null : preloaded ? (
        <SitewideAnnouncementRow initial={initial.announcementState?.announcement} className={cn('home-notice', streamedArrival)} />
      ) : (
        <SitewideAnnouncementRow className="home-notice" />
      )}
      <FeedSection
        tabs={session ? tab : null}
        onTab={(id) => setFilter(id === 'friends' ? 'friends' : 'all')}
        onWarm={(id) => prefetchFilter(id === 'friends' ? 'friends' : 'all')}
        live={
          session && caught?.since && caught.newCount > 0 && tab === 'all' ? (
            <VisitLine since={caught.since} newCount={caught.newCount} className="home-feed__live" />
          ) : null
        }
        label={t('home-feed-title', { defaultValue: 'Feed' })}
      >
        <FeedBody initial={initial} onCaughtUp={setCaught} />
      </FeedSection>
    </>
  );
}

/** The feed's own section: its heading, the live visit line, the tabs and the panel. */
function FeedSection({
  tabs,
  onTab,
  onWarm,
  live,
  label,
  children,
}: {
  tabs: 'all' | 'friends' | null;
  onTab?: (id: string) => void;
  /** Warm a tab's posts before it is picked. */
  onWarm?: (id: string) => void;
  live?: React.ReactNode;
  label: string;
  children: React.ReactNode;
}) {
  const { t } = useTranslation('feed');
  const tab = tabs ?? 'all';
  return (
    <section id="home-feed" className="home-feed" aria-labelledby="home-feed-h" data-slot="home-feed">
      <div className="home-feed__head">
        <h2 id="home-feed-h" className="home-h2">
          {label}
        </h2>
        {/* Spec decision 4: one live line, only after a previous visit, bookending the caught-up divider. */}
        {live}
      </div>
      {/* A choice needs two: signed out there is only "For you", so the heading stands alone. */}
      {tabs ? (
        <Tabs
          tabs={[
            { id: 'all', label: t('feed-for-you', { defaultValue: 'For you' }) },
            { id: 'friends', label: t('feed-following', { defaultValue: 'Following' }) },
          ]}
          value={tab}
          onChange={(id) => onTab?.(id)}
          prefetch={onWarm}
          idBase="home"
          aria-label={t('feed-view-heading-rewrite', { defaultValue: 'Choose your feed' })}
          className="home-feed__tabs"
        />
      ) : null}
      <div
        role={tabs ? 'tabpanel' : undefined}
        id={`home-panel-${tab}`}
        aria-labelledby={tabs ? `home-tab-${tab}` : undefined}
      >
        {children}
      </div>
    </section>
  );
}

/** While the first page streams: the feed's heading, the composer and rows (the hero and Stations are already drawn). */
function HomeSkeleton() {
  const { t } = useTranslation('feed');
  return (
    <>
      <FeedSection tabs={null} label={t('home-feed-title', { defaultValue: 'Feed' })}>
        <FeedSkeleton />
      </FeedSection>
    </>
  );
}

/**
 * The home page (Orbit): the studio's own line, "RMH Studios Presents", as a compact hero deck with a 3D laptop (owner,
 * 2026-12-15: no release hero; releases and patch notes have their own announcements card), a row of four Stations,
 * the "What's new" card (patch notes, new games and apps, the live announcement: components/home/HomeUpdates.tsx), then
 * the feed. The hero and the Stations need no data, and the card's items come with the loader, so all three are drawn
 * at once and never wait for, or remount with, the streamed first page of the For You timeline; the laptop is never
 * restarted by the feed's arrival. More pages load as you reach the end.
 */
export function HomeFeed({
  initialFeed,
  updates = null,
}: {
  initialFeed?: Promise<InitialFeed> | null;
  /** The "What's new" card's items, from the loader (null: the read missed its grace, and there is no card). */
  updates?: HomeUpdates | null;
}) {
  const rootRef = useRef<HTMLElement | null>(null);
  useSpotlight(rootRef);
  // Coming back to `/` within a visit, the store already holds the timeline, and FeedBody renders from the store
  // whenever it has items, ignoring the streamed page. Waiting on `<Await>` for that page anyway put the skeleton up for
  // the fetch in front of posts that were already in memory. Read once at mount, so the branch can never flip and
  // remount the feed; always false under SSR and hydration, where the store is pristine.
  const [fromStore] = useState<boolean>(() => {
    const s = useFeedStore.getState();
    return s.initialized && s.items.length > 0;
  });
  // The card carries the live announcement (it is pinned first there), so the feed's own notice row stands down.
  const noticeInCard = !!updates?.items.some((item) => item.live);

  return (
    <section ref={rootRef} data-slot="site-main-column" className="home-orbit">
      <HomeHero />
      <HomeStations />
      {updates && updates.items.length > 0 ? <HomeUpdatesCard items={updates.items} /> : null}
      {fromStore ? (
        <HomeBody initial={NO_STREAMED_PAGE} noticeInCard={noticeInCard} />
      ) : initialFeed ? (
        <ArrivalSuspense fallback={<HomeSkeleton />} wrap={false}>
          <Await promise={initialFeed}>{(data) => <HomeBody initial={data} noticeInCard={noticeInCard} />}</Await>
        </ArrivalSuspense>
      ) : (
        <HomeSkeleton />
      )}
    </section>
  );
}
