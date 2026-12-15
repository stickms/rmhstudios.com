/**
 * RMH Deadlock layout route: the full-screen tracker frame around `/deadlock` and everything under it.
 *
 * Public and indexable; the admin controls gate themselves and their endpoints refuse anyone else. Each child route
 * writes its own `head()`; this one links the app's stylesheet and Valve's two faces (app/fonts/deadlock.css), both
 * preloaded because every screen opens on them.
 * It sits at the top level, so it supplies its own error and not-found frames.
 */
import { createFileRoute, Outlet } from '@tanstack/react-router';
import { RouteErrorFallback } from '@/components/errors/RouteErrorFallback';
import { NotFound } from '@/components/errors/NotFound';
import fontsCss from '@/app/fonts/deadlock.css?url';
import pulpFont from '@/app/fonts/valve/valve-pulp-bold.woff2?url';
import oracleFont from '@/app/fonts/valve/valve-oracle-semibold.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { DeadlockApp } from '@features/deadlock/ui/DeadlockApp';
import deadlockCss from '@features/deadlock/ui/deadlock.css?url';

export const Route = createFileRoute('/deadlock')({
  head: () => ({
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(pulpFont),
      preloadFont(oracleFont),
      { rel: 'stylesheet', href: deadlockCss },
    ],
  }),
  component: () => (
    <DeadlockApp>
      <Outlet />
    </DeadlockApp>
  ),
  errorComponent: (props) => (
    <DeadlockApp>
      <RouteErrorFallback {...props} />
    </DeadlockApp>
  ),
  notFoundComponent: () => (
    <DeadlockApp>
      <NotFound />
    </DeadlockApp>
  ),
});
