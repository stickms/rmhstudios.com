import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { listsQuery, prefsQuery } from '@features/medschools/medschools.queries';
import { ListsPage } from '@features/medschools/ui/lists/ListsPage';

/**
 * /med/lists: the signed-in member's saved lists and preferences. Private (noindex, not in the sitemap); its
 * data comes from `me/**`, which declares no cache. Signed out, the loader's fetches fail quietly and the page shows
 * the site's sign-in prompt (precedent: `tracker.tsx`, `wallet.tsx`).
 */
export const Route = createFileRoute('/med/lists')({
  head: definePage({
    path: '/med/lists',
    title: 'My lists | RMH Med Schools',
    description: 'Your private saved medical school lists and preferences.',
    noIndex: true,
  }),
  loader: async ({ context }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, listsQuery()),
      prefetchRouteQuery(context.queryClient, prefsQuery()),
    ]);
    return undefined;
  },
  component: ListsPage,
  // While the loader runs past the router's pending delay, the page itself in its loading state (the app's own
  // head and skeletons, inside the med frame), not the generic full-screen ring. Lazy, from the module `component`
  // already splits into, so nothing joins the entry chunk and the router preloads it with the route.
  pendingComponent: lazyRouteComponent(() => import('@features/medschools/ui/lists/ListsPage'), 'ListsPage'),
});
