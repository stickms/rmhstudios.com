/**
 * The tracker's route loaders, loaded on demand (`await import(...)` in app/routes/deadlock/): a route module's
 * top-level imports land in the shared entry every page of the site downloads (check-bundle-budget), and the contract
 * and query options are only needed once a /deadlock page is opened.
 */
import type { QueryClient } from '@tanstack/react-query';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { assetsQuery, stackQuery } from './queries';

/** The stack page: the overview and the picture list, together. */
export async function loadStack(queryClient: QueryClient): Promise<void> {
  await Promise.all([prefetchRouteQuery(queryClient, stackQuery()), prefetchRouteQuery(queryClient, assetsQuery())]);
}

/**
 * A player or match page: only the picture list is awaited. Reading an account off the stack is live and can take
 * seconds, so the page renders its loading state at once and fills in.
 */
export async function loadAssets(queryClient: QueryClient): Promise<void> {
  await prefetchRouteQuery(queryClient, assetsQuery());
}
