import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { feedsQuery } from '@/lib/discovery/feeds.queries';
import { userListsQuery } from '@/lib/lists/list-feed.queries';
import { FeedsPage } from '@/components/discovery/FeedsPage';
import { FEEDS_TABS, type FeedsTab } from '@/components/discovery/feeds-tabs';

export const Route = createFileRoute('/_site/feeds/')({
  head: () => ({
    meta: [{ title: 'Feeds | RMH Studios' }, { name: 'description', content: 'Feeds that gather posts by the people, tags and words you choose. Make one or follow someone else\'s.' }, { name: 'robots', content: 'noindex, follow' }],
  }),
  validateSearch: (search: Record<string, unknown>): { tab?: FeedsTab } =>
    FEEDS_TABS.includes(search.tab as FeedsTab) && search.tab !== 'feeds'
      ? { tab: search.tab as FeedsTab }
      : {},
  // `?tab=` is read from the location, not through `loaderDeps` (as on /progress and /store): a dep made every tab click
  // a new match and a loader run. The loader seeds the tab a visit opens on; the strip warms the others (FeedsPage).
  staleTime: 60_000,
  // Signed out the fetch fails quietly and the page shows its sign-in prompt.
  loader: async ({ context, location }) => {
    const tab = (location.search as { tab?: FeedsTab }).tab ?? 'feeds';
    if (tab === 'lists') await prefetchRouteQuery(context.queryClient, userListsQuery());
    if (tab === 'feeds') await prefetchRouteQuery(context.queryClient, feedsQuery());
  },
  component: FeedsRoute,
});

function FeedsRoute() {
  const { tab = 'feeds' } = Route.useSearch();
  const navigate = useNavigate();
  return (
    <FeedsPage
      tab={tab}
      onTabChange={(next) =>
        void navigate({
          to: '/feeds',
          search: next === 'feeds' ? {} : { tab: next },
          replace: true,
        })
      }
    />
  );
}
