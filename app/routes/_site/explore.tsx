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
import { isExploreSection, isExploreTab, type ExploreTabId } from '@/components/feed/explore-tabs';
import type { HubId } from '@/lib/explore-index';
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
  validateSearch: (search: Record<string, unknown>): { q: string; tab: ExploreTabId; section?: HubId } => ({
    q: (search.q as string) || '',
    // Tabs are declared once in lib/search/types so the page, the API and the
    // result renderer can never disagree about which corpora a tab covers.
    tab: isExploreTab(search.tab) ? search.tab : ('top' as ExploreTabId),
    // One hub's section on its own (the index's rows, the sidebar's and the map's hubs: ExploreSections `only`).
    // Optional, so the many links to `/explore` that name only `q` and `tab` stay valid.
    ...(isExploreSection(search.section) ? { section: search.section } : {}),
  }),
  // The defaults never reach the URL. Without this the canonical form of a
  // bare `/explore` — the nav's own link — was `/explore?q=&tab=top`, so every
  // direct visit, reload and shared link answered with a 307 and paid a second
  // round trip before the first byte of the page (docs/archive/2026/ui-perf-audit-2026-10-09.md,
  // LOAD-1). Stripping them makes `/explore` its own canonical address.
  search: { middlewares: [stripSearchParams({ q: '', tab: 'top' as ExploreTabId })] },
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
  // The nebula's supernova is the page's entrance: the orbit turn only swings the old page away over it (lib/route/
  // arrival.ts). The supernova starts as the page lands, drawn in a worker, so the turn cannot stall it.
  staticData: { ownEntrance: true },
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
  const { q, tab, section } = Route.useSearch();
  const { discovery, sidebar, index } = Route.useLoaderData();
  const { officialBuilds, userBuilds, blogPosts } = sidebar;

  // No `rightSidebar`. `PageLayout` portals one into the shell's live rail
  // (components/shell/margin-slot.tsx), and the rail is not empty to begin with —
  // it already carries search, Trending and "Who to follow". Handing it
  // `RightSidebar` put a second, differently-titled copy of the same
  // recommendations in a panel nested inside the rail. Discovery on the
  // discovery page belongs in the column; the rail's ambient half stands alone.
  //
  // Not `wide`: the column is the reading column every page has (owner, 2026-12-08: "I don't like how the explore
  // and library pages are wider than normal"), and the sections under the landing's map keep to it. The map itself is
  // the one exception (owner, 2026-12-14: a full-screen "nebula" with the sidebar still there): the stage runs from the
  // stem to the window's edge and the margin and the altimeter step aside for it (ExploreNebula, `NoMargin`,
  // nebula.css).
  return (
    <PageLayout
      title={t('explore-title', { defaultValue: 'Explore' })}
      description={t('explore-subtitle', {
        defaultValue: 'Search people, posts, builds and writing across RMH Studios.',
      })}
    >
      <SavedSearches currentQuery={q} />
      <ExploreColumn
        index={index}
        initialQuery={q}
        initialTab={tab}
        section={section}
        discovery={discovery}
        officialBuilds={officialBuilds}
        userBuilds={userBuilds}
        blogPosts={blogPosts}
      />
    </PageLayout>
  );
}
