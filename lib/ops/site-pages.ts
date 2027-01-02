import { DYNAMIC_ROUTES, EXCLUDED_ROUTES, STATIC_ROUTES, catalogRoutes } from '@/lib/sitemap';
import { RUM_THRESHOLDS, classifyRumRoute, getRumRouteLabel } from '@/lib/rum-slo';

let pages: Set<string> | null = null;

/** The first segment of every page the site has: public, signed-in and dynamic. */
export function sitePages(): Set<string> {
  return (pages ??= new Set(
    [
      ...[...STATIC_ROUTES, ...catalogRoutes()].map((entry) => entry.loc),
      ...Object.keys(EXCLUDED_ROUTES),
      ...Object.keys(DYNAMIC_ROUTES),
    ].map(getRumRouteLabel),
  ));
}

/** What the Rust API marks a slow page by: the budgets of each class, and the class of every page not `interactive`. */
export function speedBudgets() {
  const classed = [...sitePages()].map((page) => [page, classifyRumRoute(page)] as const);
  return {
    budgets: RUM_THRESHOLDS,
    classes: Object.fromEntries(classed.filter(([, routeClass]) => routeClass !== 'interactive')),
  };
}
