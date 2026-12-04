/**
 * Whether the flyover boots on this route (V-24). The installer on the critical path cannot afford the surfaces table
 * (23 patterns and the exclusions), so it only checks that a marker is on the page; this is the first thing the lazy
 * boot chunk does: stop unless the route's row is enabled or `?flyover=on` forces it (03's QA override, which is how
 * Wave 1 checks `/`). After the last surface feature has enabled its rows, every marker belongs to an enabled row.
 */
import { surfaceFor } from './surfaces';

export function routeAllowed(pathname: string, search: string): boolean {
  if (surfaceFor(pathname)?.enabled === true) return true;
  return /[?&]flyover=on(?:&|#|$)/.test(search);
}
