/**
 * FR-I7: which pages take part in the idle takeover. Pure and client-safe; the only import is the constants.
 */
import { IDLE_STILL_SECTIONS, IDLE_SUPPRESSED_PATHS } from '../engine/constants';

// Segment-aware prefix: '/med/ask' covers '/med/ask' and '/med/ask/x', not '/med/asking'. The router matches a path
// in any letter case, so '/Canvas' is the canvas page.
function isUnder(pathname: string, entries: readonly string[]): boolean {
  const path = pathname.toLowerCase();
  return entries.some((p) => path === p || path.startsWith(`${p}/`));
}

/**
 * A suppressed path never takes part. Otherwise every page in the site shell does, and a page outside it does only
 * when it is in a still section, so a new game is out by default.
 */
export function idleRouteAllowed(pathname: string, inSiteShell: boolean): boolean {
  if (isUnder(pathname, IDLE_SUPPRESSED_PATHS)) return false;
  return inSiteShell || isUnder(pathname, IDLE_STILL_SECTIONS);
}
