import { createFileRoute, stripSearchParams } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { ExploreColumn } from '@/components/feed/ExploreColumn';
import { SavedSearches } from '@/components/search/SavedSearches';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { getRequestSession } from '@/lib/auth-session.server';
import { listExplore } from '@/lib/explore.server';
import { buildExploreIndex } from '@/lib/explore-index.server';
import { getExploreStats } from '@/lib/explore-stats.server';
import { getSidebarData } from '@/lib/sidebar-data';
import { exploreView, type ExploreTabId } from '@/components/feed/explore-tabs';
/**
 * The one discovery destination.
 *
 * `/explore` and `/search` were two pages doing the same job — both titled
 * "Explore", with overlapping recommendations and an AI box each; the nav
 * pointed at one and the sitemap listed the other. They are merged here:
 * discovery when the field is empty, results when it isn't. `/search` redirects
 * in, carrying `q` and `tab`, so every saved search, share and bookmark still
 * lands on the right view.
 */

// Prefetch both payloads server-side so the page is complete at first paint
// (SSR) and prefetched on hover intent instead of fetched on mount. The tips
// leaderboard stays client-fetched — it is below the fold and shouldn't hold up
// a blocking loader.
const fetchExplore = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  const [discovery, sidebar, stats] = await Promise.all([
    listExplore(session?.user?.id ?? null),
    getSidebarData(),
    getExploreStats(),
  ]);
  // The landing view's map of the site, laid out once here so the catalog never reaches the client bundle.
  const index = buildExploreIndex(discovery, sidebar.blogPosts, stats);
  return { discovery, sidebar, index };
});

export const Route = createFileRoute('/_site/explore')({
  validateSearch: (search: Record<string, unknown>): { q: string; tab: ExploreTabId; section?: undefined } => ({
    q: (search.q as string) || '',
    // The view, from the one list of them (components/feed/explore-tabs.ts). A link from before there was one list
    // (`?section=games`, `?tab=blog`) names its view by an old name and is answered with the new one.
    tab: exploreView(search.tab, search.section),
  }),
  // The defaults never reach the URL. Without this the canonical form of a
  // bare `/explore` — the nav's own link — was `/explore?q=&tab=top`, so every
  // direct visit, reload and shared link answered with a 307 and paid a second
  // round trip before the first byte of the page (docs/archive/2026/ui-perf-audit-2026-10-09.md,
  // LOAD-1). Stripping them makes `/explore` its own canonical address.
  // `section` is an old link's word for the view; `tab` has already taken it over, so it leaves the address.
  search: { middlewares: [stripSearchParams({ q: '', tab: 'top' as ExploreTabId }), stripSearchParams(['section'])] },
  // The loader also runs on a link's intent (the router preloads on hover, focus and touch), so it starts the nebula's
  // renderer then: its worker's code is loaded and waiting when the stage mounts (components/explore/nebula/warm.ts).
  // Imported dynamically, beside the data, because this module's top-level imports are in the entry every page loads
  // and the entry's budget is exact (scripts/check-bundle-budget.ts). Not on the server, where there is nothing to warm.
  loader: () => {
    if (typeof window !== 'undefined') void import('@/components/explore/nebula/warm').then((m) => m.warmNebula());
    return fetchExplore();
  },
  // Discovery moves on the scale of minutes, so a preload (a link's intent) stays good for five rather than the
  // router's thirty seconds, and a reader who browses the feed a while still lands on Explore without a wait.
  preloadStaleTime: 5 * 60_000,
  // The same for a visit: every view and every query is this one payload, so moving between them never asks again.
  staleTime: 5 * 60_000,
  // The nebula's supernova is the page's entrance (lib/route/arrival.ts), so the page comes up through its dusk rather
  // than turning in. Only where there is a nebula: results, a tab and one hub's section are pages like any other.
  staticData: { ownEntrance: (s) => s.tab === 'top' && String(s.q ?? '').trim().length < 2 },
  head: () => ({
    meta: buildMeta({
      title: 'Explore | RMH Studios',
      description:
        'Search people, posts, builds and writing, or see what the RMH Studios community is talking about right now.',
      path: '/explore',
    }),
    // Canonical stays query-less: `?q=` is a view of this page, not a page of
    // its own, and a results URL per query is exactly the thin duplication the
    // old /search route was `noindex` to avoid.
    links: [buildCanonical('/explore')],
  }),
  component: ExplorePage,
});

function ExplorePage() {
  const { t } = useTranslation('site');
  const { q, tab } = Route.useSearch();
  const { discovery, sidebar, index } = Route.useLoaderData();
  const { officialBuilds, userBuilds, blogPosts } = sidebar;

  // No `rightSidebar`. `PageLayout` portals one into the shell's live rail
  // (components/shell/margin-slot.tsx), and the rail is not empty to begin with —
  // it already carries search, Trending and "Who to follow". Handing it
  // `RightSidebar` put a second, differently-titled copy of the same
  // recommendations in a panel nested inside the rail. Discovery on the
  // discovery page belongs in the column; the rail's ambient half stands alone.
  //
  // No margin on any view (owner, 2026-12-18: "i want all the sections to use the horizontal space"; 2026-12-27: "the
  // right sidebar also looks weird on the explore page tabs"): ExploreColumn's `NoMargin` leaves the end track empty, and
  // the map, the sections and the strip run from the stem to the window's edge (nebula.css, explore-sections.css).
  return (
    <PageLayout
      title={t('explore-title', { defaultValue: 'Explore' })}
    >
      <SavedSearches currentQuery={q} />
      <ExploreColumn
        index={index}
        urlQuery={q}
        view={tab}
        discovery={discovery}
        officialBuilds={officialBuilds}
        userBuilds={userBuilds}
        blogPosts={blogPosts}
      />
    </PageLayout>
  );
}
