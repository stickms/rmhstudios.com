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
import { NoMargin } from '@/components/shell/NoMargin';
import { WorldButton } from '@/components/world/WorldButton';
import { getSidebarData } from '@/lib/sidebar-data';
import { isExploreTab, type ExploreTabId } from '@/components/feed/explore-tabs';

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
  validateSearch: (search: Record<string, unknown>) => ({
    q: (search.q as string) || '',
    // Tabs are declared once in lib/search/types so the page, the API and the
    // result renderer can never disagree about which corpora a tab covers.
    tab: isExploreTab(search.tab) ? search.tab : ('top' as ExploreTabId),
  }),
  // The defaults never reach the URL. Without this the canonical form of a
  // bare `/explore` — the nav's own link — was `/explore?q=&tab=top`, so every
  // direct visit, reload and shared link answered with a 307 and paid a second
  // round trip before the first byte of the page (docs/archive/2026/ui-perf-audit-2026-10-09.md,
  // LOAD-1). Stripping them makes `/explore` its own canonical address.
  search: { middlewares: [stripSearchParams({ q: '', tab: 'top' as ExploreTabId })] },
  loader: () => fetchExplore(),
  // The home page preloads this route once it is idle (components/world/WorldHost.tsx), so Explore arrives with its
  // data in hand. Discovery moves on the scale of minutes, so that preload stays good for five rather than the
  // router's thirty seconds, and a reader who browses the feed a while still lands on Explore without a wait.
  preloadStaleTime: 5 * 60_000,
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
  // it already carries Trending and "Who to follow". Handing it `RightSidebar`
  // put a second, differently-titled copy of the same recommendations
  // ("Recommended Users") in a panel nested inside the rail, above an "Explore
  // everything" link pointing at this very page. The third copy was in the main
  // column: `ExploreRecommendations` renders official builds, user builds,
  // people and writing per tab, which is what this page is FOR. Discovery on the
  // discovery page belongs in the column; the rail's ambient half stands alone.
  return (
    <PageLayout
      wide
      title={t('explore-title', { defaultValue: 'Explore' })}
      description={t('explore-subtitle', {
        defaultValue: 'Search people, posts, builds and writing across RMH Studios.',
      })}
    >
      {/* The index needs the width, as Shopify's does: no margin column, and the column fills the window (wide). Search
          results keep a reading measure (explore-index.css). The margin's Trending and "Who to follow" are drawn in the
          index itself. */}
      <NoMargin />
      {/* Explore reads flat; this opens it in the 3D world (components/world/WorldHost.tsx). No key does: `~` opens Explore. */}
      <WorldButton />
      <SavedSearches currentQuery={q} />
      <ExploreColumn
        index={index}
        initialQuery={q}
        initialTab={tab}
        discovery={discovery}
        officialBuilds={officialBuilds}
        userBuilds={userBuilds}
        blogPosts={blogPosts}
      />
    </PageLayout>
  );
}
