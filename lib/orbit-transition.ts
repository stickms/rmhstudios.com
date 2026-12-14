import type { TempoLevel } from '@/lib/tempo';
import { isAppRoute } from '@/lib/prepaint/route';

/**
 * THE ORBIT TRANSITION (Orbit, owner 2026-12-14: "I want people to be AMAZED"). Moving between the site's places turns
 * the page round the planet: the page you leave swings away on one side and the next swings in from the other, on the
 * side that matches where the place sits in the navigation (and where a sideways swipe on the docked globe sends you).
 * Going deeper within a place (a list to an item) the page sinks in; coming back up it rises.
 *
 * It rides the View Transitions API through the router (`defaultViewTransition` in app/router.tsx): this file decides
 * the transition's TYPE, and orbit-signature.css draws each type on the shell's <main> only, so the stem, the margin and
 * the globe stay where they are. `false` means no transition at all, and the page changes as it did before:
 *
 *  - a browser without view transition types, a pointer or setting that asks for no motion (Still, reduced motion);
 *  - the reader is rushing (lib/tempo.ts): a second navigation hard on the first is simply there;
 *  - either end is not one of the site's places (a full-screen game or app has its own way in);
 *  - only the query or the hash changed, or the place and the depth are the same (a tab under one place keeps its own
 *    motion).
 *
 * COST: one snapshot of the column on each side, composited for 340ms times the tempo; nothing runs between navigations.
 */

export type OrbitType = 'orbit-next' | 'orbit-prev' | 'orbit-in' | 'orbit-out';

/**
 * Every place the stem carries, in its order, read from the stem's own links at the moment of the navigation (the
 * old page's, which is the same stem). Read from the page rather than imported from the navigation table, so the
 * router's entry does not carry the table and its icons.
 */
function stemOrder(): string[] {
  return [...document.querySelectorAll<HTMLAnchorElement>('.site-sidebar a.site-sidebar__link[href]')]
    .map((a) => a.getAttribute('href') ?? '')
    .filter((href) => href.startsWith('/'));
}

/** The place a path belongs to: its index in `order`, the longest matching destination winning. */
export function placeIndex(pathname: string, order: readonly string[]): number {
  let best = -1;
  let bestLength = -1;
  order.forEach((href, i) => {
    const matches = href === '/' ? pathname === '/' : pathname === href || pathname.startsWith(`${href}/`);
    if (!matches) return;
    const length = href === '/' ? 1 : href.length;
    if (length > bestLength) {
      best = i;
      bestLength = length;
    }
  });
  return best;
}

const depth = (pathname: string) => pathname.split('/').filter(Boolean).length;

/** Which transition a move from `from` to `to` takes, or false for none. Pure: the caller checks motion and tempo. */
export function orbitTypeFor(from: string | undefined, to: string, order: readonly string[]): OrbitType | false {
  if (!from || from === to) return false;
  const a = placeIndex(from, order);
  const b = placeIndex(to, order);
  if (a < 0 || b < 0) return false;
  if (a !== b) return b > a ? 'orbit-next' : 'orbit-prev';
  const da = depth(from);
  const db = depth(to);
  if (da === db) return false;
  return db > da ? 'orbit-in' : 'orbit-out';
}

let lastOrbitAt = -Infinity;
let appRoutes: { excluded: string[]; exceptions: string[] } | null = null;

/** Is `pathname` a full-screen app's, by the list the pre-paint block carries? Read once. */
function appRoute(pathname: string): boolean {
  if (!appRoutes) {
    appRoutes = { excluded: [], exceptions: [] };
    try {
      const cfg = JSON.parse(document.getElementById('rmh-prepaint')?.textContent || '{}') as {
        theme?: { excluded?: string[]; exceptions?: string[] };
      };
      appRoutes = { excluded: cfg.theme?.excluded ?? [], exceptions: cfg.theme?.exceptions ?? [] };
    } catch {
      // No list: every place counts as the shell's, as before.
    }
  }
  return isAppRoute(pathname, appRoutes.excluded, appRoutes.exceptions);
}

/** Can this browser run a typed view transition? Always false on the server. */
export function orbitTransitionsSupported(): boolean {
  return (
    typeof document !== 'undefined' &&
    typeof document.startViewTransition === 'function' &&
    typeof CSS !== 'undefined' &&
    CSS.supports('selector(:active-view-transition-type(a))')
  );
}

interface MoveInfo {
  fromLocation?: { pathname: string };
  toLocation: { pathname: string };
  pathChanged: boolean;
}

/** The orbit type this move would take right now, or false: every check the transition makes, without recording it. */
function orbitTypeNow(info: MoveInfo): OrbitType | false {
  if (!info.pathChanged || typeof document === 'undefined') return false;
  const html = document.documentElement;
  if (html.getAttribute('data-jelly-motion') === 'still') return false;
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return false;
  if ((html.getAttribute('data-tempo') as TempoLevel | null) === 'rush') return false;
  // Only a page drawn in the site's shell turns, into another: a full-screen app (the games library, a game) is left to
  // its own entrance. The app routes are the pre-paint config's list (lib/prepaint/theme-routes.ts), already in the page.
  if (!document.querySelector('.site-shell') || appRoute(info.toLocation.pathname)) return false;
  return orbitTypeFor(info.fromLocation?.pathname, info.toLocation.pathname, stemOrder());
}

/**
 * The router's `types` callback: the type for this navigation, or false when the page should simply change. `ownEntrance`:
 * the next page plays an entrance of its own (lib/route/arrival.ts), so it is not swung in; `orbit-own` has the old page
 * swing away over it instead (orbit-signature.css).
 */
export function orbitTransitionTypes(info: MoveInfo, ownEntrance = false): string[] | false {
  const type = orbitTypeNow(info);
  if (!type) return false;
  lastOrbitAt = performance.now();
  return ownEntrance ? [type, 'orbit-own'] : [type];
}

/**
 * THE DEPARTURE (owner, 2026-12-14: "animations should play as the page loads; right now the page loads, then the
 * animation plays"). The router starts its view transition only once the next page's data and code are in, so the turn
 * used to begin after the wait. Now the turn begins at the click: `data-orbit-leaving` on <html> starts the column
 * swinging away (orbit-signature.css) while the next page loads, the transition's snapshot of the old page is taken
 * mid-swing, and the turn finishes from there. The mark comes off at the commit (`onLoad`, inside the transition's
 * update, after the old snapshot), so the new page is drawn unturned; `onResolved` clears it if the move was cancelled.
 *
 * Cost: one attribute on a click, and a 220ms transform and opacity transition on one element, on the compositor.
 */
export function installOrbitDeparture(router: {
  subscribe: (event: 'onBeforeNavigate' | 'onLoad' | 'onResolved', fn: (info: MoveInfo) => void) => () => void;
}): () => void {
  const html = document.documentElement;
  const clear = () => html.removeAttribute('data-orbit-leaving');
  const offs = [
    router.subscribe('onBeforeNavigate', (info) => {
      const type = orbitTransitionsSupported() ? orbitTypeNow(info) : false;
      if (type) html.setAttribute('data-orbit-leaving', type);
      else clear();
    }),
    router.subscribe('onLoad', clear),
    router.subscribe('onResolved', clear),
  ];
  return () => {
    offs.forEach((off) => off());
    clear();
  };
}

/** Did a navigation in the last moment start an orbit transition? Then the shell's own arrival fade stands down. */
export function orbitTransitionRecent(now = performance.now()): boolean {
  return now - lastOrbitAt < 700;
}
