import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { createServerFn } from '@tanstack/react-start';
import { CommunitiesColumn } from '@/components/feed/CommunitiesColumn';
import { CommunitiesShell, CommunitiesTabs } from '@/components/feed/CommunitiesPending';
import { useQueryClient } from '@tanstack/react-query';
import { EventsColumn, eventsQuery } from '@/components/events/EventsColumn';
import { SpacesColumn, liveSpacesQuery } from '@/components/spaces/SpacesColumn';
import { useSession } from '@/components/Providers';
import { getRequestSession } from '@/lib/auth-session.server';
import { listCommunities } from '@/lib/communities/directory.server';

// `/communities` is the merged social-graph hub: the communities directory plus
// the former `/events` and `/spaces` index pages, now tabs. The active tab is
// mirrored into `?tab=` so deep links, redirects (from the retired routes), and
// back-navigation land on the right surface.
const COMMUNITIES_TABS = ['communities', 'events', 'spaces'] as const;
type CommunitiesTab = (typeof COMMUNITIES_TABS)[number];

// Fetch the community list server-side so the directory (the default tab) is
// present at first paint (SSR) and prefetched on hover intent. Events/Spaces
// fetch their own data client-side, so the loader stays a single dataset.
const fetchCommunities = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return { communities: await listCommunities({ userId: session?.user.id ?? null }) };
});

export const Route = createFileRoute('/_site/communities')({
  head: () => ({
    meta: buildMeta({
      title: 'Communities | RMH Studios',
      description:
        'Find and join public communities: spaces, events and group discussion.',
      path: '/communities',
    }),
    links: [buildCanonical('/communities')],
  }),
  // `tab` is optional (omitted for the default) so existing `to="/communities"`
  // links stay valid; the component reads it with a `'communities'` default.
  validateSearch: (search: Record<string, unknown>): { tab?: CommunitiesTab } => {
    const tab = search.tab;
    return COMMUNITIES_TABS.includes(tab as CommunitiesTab) ? { tab: tab as CommunitiesTab } : {};
  },
  loader: async () => await fetchCommunities(),
  // Cold navigations (loader not yet prefetched) show a layout-matched skeleton
  // rather than the generic route fallback, so the real page swaps in without a
  // shift.
  // In its own module and loaded lazily: a route's pendingComponent is not split out of the route module, so a static
  // one would sit in the entry chunk every page downloads. The router preloads it with the route.
  pendingComponent: lazyRouteComponent(() => import('@/components/feed/CommunitiesPending'), 'CommunitiesPending'),
  component: CommunitiesPage,
});

function CommunitiesPage() {
  const { communities } = Route.useLoaderData();
  const { tab = 'communities' } = Route.useSearch();
  const queryClient = useQueryClient();
  const { data: session } = useSession();
  // Events and Spaces fetch on the client: warm their first view before the tab is picked, so the switch draws at once.
  const prefetchTab = (next: string) => {
    if (next === 'events') void queryClient.prefetchQuery(eventsQuery('upcoming', !!session));
    else if (next === 'spaces') void queryClient.prefetchQuery(liveSpacesQuery());
  };

  return (
    <CommunitiesShell>
      <CommunitiesTabs active={tab} prefetch={prefetchTab} />

      {tab === 'communities' && (
        <div
          role="tabpanel"
          id="communities-panel-communities"
          aria-labelledby="communities-tab-communities"
        >
          <CommunitiesColumn initialCommunities={communities} embedded />
        </div>
      )}
      {tab === 'events' && (
        <div role="tabpanel" id="communities-panel-events" aria-labelledby="communities-tab-events">
          <EventsColumn embedded />
        </div>
      )}
      {tab === 'spaces' && (
        <div role="tabpanel" id="communities-panel-spaces" aria-labelledby="communities-tab-spaces">
          <SpacesColumn />
        </div>
      )}
    </CommunitiesShell>
  );
}
