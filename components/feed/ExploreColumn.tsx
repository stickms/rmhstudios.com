import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useDebouncedCallback } from '@/hooks/useDebouncedCallback';
import { queryOptions, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Link, useNavigate } from '@tanstack/react-router';
import { ArrowLeft, Rss } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Spinner } from '@/components/ui/spinner';
import { EmptyState } from '@/components/ui/empty-state';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { SearchHitRowSkeletons } from './SearchHitRowSkeleton';
import { useArrival } from '@/components/ui/arrive';
import { SearchHitSection, useKindHeading } from '@/components/search/SearchHitRow';
import { ExploreAsk } from './ExploreAsk';
import {
  ExploreRecommendations,
  type DiscoveryData,
  type DiscoveryOfficialBuild,
  type DiscoveryUserBuild,
  type DiscoveryBlogPost,
  type ExploreTab,
} from './ExploreRecommendations';
import { PageTabs } from './PageTabs';
import { SectionsList } from '@/components/shell/SectionsList';
import { EXPLORE_TAB_IDS, SECTIONS_TAB, type ExploreTabId } from './explore-tabs';
import { Spine } from '@/components/ui/spine';
import { SearchField } from '@/components/ui/search-field';
import { IconButton } from '@/components/ui/icon-button';
import { SurpriseButton } from '@/components/discovery/SurpriseButton';
import { sectionFromHash } from '@/components/explore/ExploreIndex';
import { ExploreNebula } from '@/components/explore/nebula/ExploreNebula';
import { nebulaAtRest } from '@/components/explore/nebula/ref';
import { ExploreSections, ExploreSidebarIndex } from '@/components/explore/ExploreSections';
import { DeferOnNavigate, isPageSwitch } from '@/components/ui/defer-on-navigate';
import type { ExploreIndexModel, HubId } from '@/lib/explore-index';
import { NoMargin } from '@/components/shell/NoMargin';
import {
  SEARCH_TAB_KINDS,
  SEARCH_TABS,
  type SearchHit,
  type SearchResponse,
  type SearchTab,
} from '@/lib/search/types';

import { api } from '@/lib/contract/client';
import { universalSearchApi } from '@/lib/feed/compose-assist.contract';
import { Button } from '@/components/ui/button';
/**
 * Tabs the discovery panel understands; the rest fall back to its `top` mix.
 *
 * This is every tab in `SEARCH_TABS`, and it has to stay that way. When it held
 * only the first five, Library and Games & Apps fell through to `top` with an
 * empty field — so two of the seven filters swapped the URL and the underline
 * and then rendered the identical social mix. `ExploreTab` in
 * `ExploreRecommendations` is the paired half: a new search tab does not
 * typecheck there until it has a discovery section.
 */
const EXPLORE_TABS: ReadonlySet<string> = new Set(SEARCH_TABS);

/**
 * One tab's results for one query, cached so going back to a tab already searched shows its results at once, and so
 * the tab strip can warm a tab before it is picked. `assist` is the widened second pass, kept apart from the first.
 */
const searchQuery = (q: string, tab: SearchTab, assist: boolean) =>
  queryOptions({
    queryKey: ['explore-search', tab, q, assist] as const,
    queryFn: () => api(universalSearchApi, { query: { q, tab, ...(assist ? { assist: '1' as const } : {}) } }),
    staleTime: 60_000,
  });

const EMPTY: SearchResponse = {
  people: [],
  posts: [],
  builds: [],
  blog: [],
  top: [],
  groups: {},
  meta: { normalized: '', topScore: 0, confidence: 'low', total: 0 },
};

/**
 * Debounce before searching, and the extra pause before spending a model call.
 * The assist pass is deliberately a *second* request: a query mid-typing looks
 * "weak" on every keystroke, and paying for expansion each time would make the
 * fast path as slow as the slow one.
 */
const SEARCH_DEBOUNCE_MS = 250;
const ASSIST_DELAY_MS = 500;
/** Below this many hits, a weak query is worth a model-assisted retry. */
const ASSIST_RESULT_THRESHOLD = 3;

/**
 * Tab labels, one static `t()` call each.
 *
 * A computed key (``t(`tab-${id}`)``) is invisible to `i18next-cli`, so the
 * key never reaches `locales/` and every non-English locale quietly serves the
 * English default. The four `tab-*` keys that already existed were only in the
 * catalog because older code happened to call them statically elsewhere.
 */
function useTabLabel(): (tab: ExploreTabId) => string {
  const { t } = useTranslation('feed');
  return (tab) => {
    switch (tab) {
      case 'top':
        return t('tab-top', { defaultValue: 'Top' });
      case 'people':
        return t('tab-people', { defaultValue: 'People' });
      case 'posts':
        return t('tab-posts', { defaultValue: 'Posts' });
      case 'builds':
        return t('tab-builds', { defaultValue: 'Builds' });
      case 'blog':
        return t('tab-writing', { defaultValue: 'Writing' });
      case 'library':
        return t('tab-library', { defaultValue: 'Library' });
      case SECTIONS_TAB:
        return t('tab-everything', { defaultValue: 'Everything' });
      case 'places':
        return t('tab-places', { defaultValue: 'Games & Apps' });
    }
  };
}

/**
 * The Explore column: discovery when there is no query, results when there is,
 * and the AI slot between the field and both.
 *
 * This is the merged page. Explore and Search were two destinations doing one
 * job — both titled "Explore", one reachable from the nav and one only from the
 * 404 page, with overlapping recommendations, two AI boxes and a search field
 * on the one that the nav did NOT link to. `/search` is a redirect now, and the
 * field, the tabs and the recommendations all live here: typing filters, and
 * clearing the field puts discovery back.
 */
export function ExploreColumn({
  initialQuery = '',
  initialTab = 'top',
  discovery,
  officialBuilds = [],
  userBuilds = [],
  blogPosts = [],
  index,
  section = '',
}: {
  initialQuery?: string;
  initialTab?: ExploreTabId;
  /** One hub's section on its own (`?section=`), from the index, the sidebar or the map's hubs. */
  section?: HubId | '';
  /** Discovery payload prefetched by the route loader (SSR at first paint). */
  discovery?: DiscoveryData | null;
  officialBuilds?: DiscoveryOfficialBuild[];
  userBuilds?: DiscoveryUserBuild[];
  blogPosts?: DiscoveryBlogPost[];
  /** The map of the site the landing view opens with (Top tab, nothing typed), laid out by the loader. */
  index?: ExploreIndexModel | null;
}) {
  const { t } = useTranslation(['feed', 'site']);
  const { data: session } = useSession();
  const tabLabel = useTabLabel();
  const kindHeading = useKindHeading();
  const navigate = useNavigate();
  const [query, setQuery] = useState(initialQuery);
  const [activeTab, setTabState] = useState<ExploreTabId>(initialTab);
  // "Everything" (owner, 2026-12-15; once "All sections") is a page of links, not a search: the search machinery keeps
  // seeing the Top tab while it is open.
  const onSections = activeTab === SECTIONS_TAB;
  const tab: SearchTab = onSections ? 'top' : activeTab;
  const [results, setResults] = useState<SearchResponse>(EMPTY);
  const [loading, setLoading] = useState(false);
  // Guards the assist pass so a query is only ever expanded once.
  const assisted = useRef<string | null>(null);
  // Discards responses that arrive after a newer request was issued.
  const requestId = useRef(0);

  // The field is not focused on arrival, on any pointer: focus on load stole the reader's place from the skip link and
  // the route announcer (a screen reader landed mid-page) and painted the ring on every visit. `/` focuses it.
  const fieldRef = useRef<HTMLInputElement | null>(null);

  // A page switch to a section (`/explore#explore-games`): the sections are built in the arrival commit, not deferred
  // to a placeholder, so the router's hash scroll finds the section, and it is brought into view again once it has
  // mounted and laid out. Read once, at mount. A first load scrolls natively, and Back or Forward restore their place.
  const [deepLink] = useState(() => (isPageSwitch() ? sectionFromHash(window.location.hash) : ''));
  useEffect(() => {
    if (!deepLink) return;
    const frame = requestAnimationFrame(() =>
      document.getElementById(deepLink)?.scrollIntoView({ block: 'start', behavior: 'instant' }),
    );
    return () => cancelAnimationFrame(frame);
  }, [deepLink]);

  // Persist the active tab to the URL (alongside any query) so the selection
  // survives refresh and is shareable, matching the rest of the app's tabs.
  const setTab = useCallback(
    (next: ExploreTabId) => {
      setTabState(next);
      void navigate({
        to: '/explore',
        // `prev` comes back loosely typed (`Record<string, unknown>`), so
        // `prev.q ?? ''` widens to `{}` and fails the route's `q: string`.
        // Narrowing here rather than casting keeps it honest about the case
        // that actually occurs: a URL carrying `?q=` with no value.
        // A tab is a view of its own: it leaves a section shown on its own.
        search: (prev) => ({
          ...prev,
          q: typeof prev.q === 'string' ? prev.q : '',
          tab: next,
          section: undefined,
        }),
        replace: true,
      });
    },
    [navigate],
  );

  const qc = useQueryClient();
  const run = useCallback(async (q: string, type: SearchTab, assist: boolean) => {
    if (q.trim().length < 2) {
      setResults(EMPTY);
      return;
    }
    const id = ++requestId.current;
    setLoading(true);
    try {
      const data = await qc.fetchQuery(searchQuery(q, type, assist));
      // A slower earlier request must not overwrite a newer one's results.
      if (id === requestId.current) setResults(data);
    } catch {
      // Offline or aborted — keep whatever is on screen.
    } finally {
      if (id === requestId.current) setLoading(false);
    }
  }, [qc]);

  const searchLater = useDebouncedCallback(
    (q: string, t: typeof tab) => run(q, t, false),
    SEARCH_DEBOUNCE_MS,
  );
  useEffect(() => {
    // A tab or query already searched shows its results at once (the widened pass first, if it ran).
    const cached =
      query.trim().length >= 2
        ? (qc.getQueryData(searchQuery(query, tab, true).queryKey) ??
          qc.getQueryData(searchQuery(query, tab, false).queryKey))
        : undefined;
    if (cached) {
      ++requestId.current;
      setResults(cached);
      setLoading(false);
      return;
    }
    searchLater(query, tab);
    return searchLater.cancel;
  }, [query, tab, searchLater, qc]);

  // Second pass: when the lexical search came back thin, give the server
  // permission to spend a model call widening the query. Only after the user has
  // stopped typing, and only once per query+tab.
  useEffect(() => {
    const q = query.trim();
    if (q.length < 2 || loading) return;
    const weak = results.meta.confidence === 'low' || results.meta.total < ASSIST_RESULT_THRESHOLD;
    if (!weak || results.meta.expandedWith) return;
    const key = `${tab}:${q}`;
    if (assisted.current === key) return;
    const timer = setTimeout(() => {
      assisted.current = key;
      void run(q, tab, true);
    }, ASSIST_DELAY_MS);
    return () => clearTimeout(timer);
  }, [query, tab, loading, results.meta, run]);

  const trimmed = query.trim();
  const hasQuery = trimmed.length >= 2;
  const { meta, top, groups } = results;

  // Top interleaves every corpus by score; a focused tab renders its kinds as
  // labelled sections in the order declared by SEARCH_TAB_KINDS.
  const sections = useMemo(() => {
    if (tab === 'top') return [];
    return SEARCH_TAB_KINDS[tab]
      .map((kind) => ({ kind, hits: groups[kind] ?? [] }))
      .filter((s) => s.hits.length > 0);
  }, [tab, groups]);

  // The Top tab separates confident hits from the tail, so "we found something
  // exact" and "this is the closest we have" don't read as one flat list.
  const { strong, weak } = useMemo(() => {
    const s: SearchHit[] = [];
    const w: SearchHit[] = [];
    for (const hit of top) (hit.confidence === 'low' ? w : s).push(hit);
    return { strong: s, weak: w };
  }, [top]);

  const hasResults = tab === 'top' ? top.length > 0 : sections.length > 0;
  // The landing view (Top, nothing typed): the hero and a section per hub, in place of the recommendations.
  const landing = !hasQuery && tab === 'top' && index != null && index.hubs.length > 0;
  // One hub's section on its own (owner, 2026-12-18: the index's rows and the map's hubs filter the page): the section
  // takes the map's place, across the same width (`NoMargin`), with the way back to the map over it.
  const only = landing && section !== '' && index?.hubs.some((hub) => hub.id === section) ? section : undefined;
  const exploreTab: ExploreTab = (EXPLORE_TABS.has(tab) ? tab : 'top') as ExploreTab;
  // Steel M9: results that replace the skeleton fade in.
  const arrival = useArrival(!hasQuery || !(loading && !hasResults));

  return (
    <div className="explore-column">
      {/* Tabs first, then the field — the shared page order (`PageTabs`). The
          field is an ordinary control that filters within whichever tab is
          selected, not the page's header; the title is `PageLayout`'s. */}
      <PageTabs
        tabs={EXPLORE_TAB_IDS.map((id) => ({ id, label: tabLabel(id) }))}
        value={activeTab}
        onChange={(id) => setTab(id as ExploreTabId)}
        prefetch={(id) => {
          // With a query typed, warm that tab's results for it.
          if (id !== SECTIONS_TAB && query.trim().length >= 2) {
            void qc.prefetchQuery(searchQuery(query, id as SearchTab, false));
          }
        }}
        aria-label={t('search-categories-aria-label', { defaultValue: 'Search categories' })}
        search={
          onSections ? undefined : (
          <div className="flex items-center gap-2">
            <SearchField
              ref={fieldRef}
              containerClassName="min-w-0 flex-1"
              value={query}
              onValueChange={setQuery}
              aria-label={t('search-input-aria-label', {
                defaultValue: 'Search people, posts, builds, and blog',
              })}
              // Short enough for the reading column beside the two icon buttons (520 to 640px); the ellipsis covers a
              // longer translation.
              className="text-ellipsis"
              placeholder={t('search-placeholder-column', {
                defaultValue: 'Search people, posts, games…',
              })}
              trailing={loading ? <Spinner size={16} className="text-site-text-muted" /> : undefined}
            />
            {/* Two quick actions as icon buttons beside the field. "Your feeds" is only for signed-in readers. */}
            {session && (
              <IconButton asChild variant="default" size="icon" label={t('explore-feeds', { ns: 'site', defaultValue: 'Your feeds' })}>
                <Link to="/feeds">
                  <Rss aria-hidden />
                </Link>
              </IconButton>
            )}
            <SurpriseButton iconOnly />
          </div>
          )
        }
      />

      {onSections ? (
        <SectionsList />
      ) : (
      <>
      {/* One AI slot, two forms — see `ExploreAsk`. */}
      <ExploreAsk query={hasQuery ? trimmed : ''} />

      {/* Signed out, /api/search answers from the static catalog only (games,
          apps, pages). Say so, rather than letting the People tab read as "no
          one by that name exists". */}
      {hasQuery && !session && (
        <p className="t-body pb-3 text-site-text-muted">
          {t('search-signed-out-scope', {
            defaultValue: 'Showing games, apps and pages.',
          })}{' '}
          <Link to="/login" search={{ callbackURL: '/explore' }} className="underline">
            {t('search-signed-out-cta', { defaultValue: 'Sign in to search people and posts' })}
          </Link>
        </p>
      )}

      {/* "Did you mean" — offered whenever the best match is not convincing, so
          a near-miss (a typo, or the wrong name for a game) is one tap from the
          right query instead of a dead end. */}
      {hasQuery && meta.suggestion && (
        <div className="t-body pb-3 text-site-text-muted">
          {t('search-did-you-mean', { defaultValue: 'Did you mean' })}{' '}
          <Button variant="ghost" size="sm" onClick={() => setQuery(meta.suggestion!)}>
            {meta.suggestion}
          </Button>
        </div>
      )}

      {index != null && <ExploreSidebarIndex model={index} current={only} />}
      {only && index ? (
        <>
          <NoMargin />
          <div className="xs-back">
            <Button asChild variant="ghost" size="sm">
              <Link to="/explore" search={{ q: '', tab: 'top' }}>
                <ArrowLeft aria-hidden className="rtl:-scale-x-100" />
                {t('explore-back-to-map', { ns: 'site', defaultValue: 'Back to the map' })}
              </Link>
            </Button>
          </div>
          <ExploreSections
            model={index}
            only={only}
            discovery={discovery}
            officialBuilds={officialBuilds}
            userBuilds={userBuilds}
            blogPosts={blogPosts}
          />
        </>
      ) : landing ? (
        <>
          <ExploreNebula model={index} />
          {/* Below the fold on arrival: on a page switch it is built once the supernova has settled or the reader heads
              down the page, whichever is first (built during it, its thirty arrivals repainted under the fold and froze
              Firefox for ten frames in the middle of the blast), in a transition React time-slices, as the
              recommendations' lower sections were (never deferred on a first load or back/forward, so an anchor or a
              restored scroll finds its section, nor on a page switch to a section's anchor). */}
          <DeferOnNavigate minHeight="100vh" enabled={!deepLink} after={nebulaAtRest}>
            <ExploreSections
              model={index}
              discovery={discovery}
              officialBuilds={officialBuilds}
              userBuilds={userBuilds}
              blogPosts={blogPosts}
            />
          </DeferOnNavigate>
        </>
      ) : !hasQuery ? (
        <ExploreRecommendations
          tab={exploreTab}
          initialData={discovery}
          officialBuilds={officialBuilds}
          userBuilds={userBuilds}
          blogPosts={blogPosts}
        />
      ) : loading && !hasResults ? (
        // Results are rows on the spine with no avatar and no action row: reserve those, on the same spine.
        <Spine aria-busy="true">
          <LoadingStatus label={t('searching', { defaultValue: 'Searching...' })} />
          <SearchHitRowSkeletons count={6} />
        </Spine>
      ) : !hasResults && !loading ? (
        <EmptyState
          className={arrival}
          description={t('no-results', {
            query: trimmed,
            defaultValue: 'No results for "{{query}}".',
          })}
        />
      ) : (
        <Spine className={arrival}>
          {tab === 'top' ? (
            <>
              <SearchHitSection hits={strong} />
              <SearchHitSection
                heading={t('search-less-certain', { defaultValue: 'Less certain matches' })}
                hits={weak}
              />
            </>
          ) : (
            sections.map(({ kind, hits }) => (
              <SearchHitSection
                key={kind}
                heading={
                  // A single-kind tab is already labelled by the tab itself.
                  sections.length > 1 ? kindHeading(kind) : undefined
                }
                hits={hits}
                showKind={sections.length > 1}
              />
            ))
          )}
        </Spine>
      )}
      </>
      )}
    </div>
  );
}
