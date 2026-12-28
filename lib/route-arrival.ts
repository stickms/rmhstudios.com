/**
 * One fade per page arrival (M5/M9, components/ui/arrive.tsx).
 *
 * A page arriving is the router's pending page giving way to the real one (components/ui/RoutePending.tsx), a move to
 * another place of the `_site` shell (components/shell/ShellEffects.tsx), or a page's whole column replacing its own
 * placeholder (lib/swap-reveal.ts). It stamps `html[data-route-arrival]` for one window, during which the CSS runs the
 * page's fade (`route-arrive`, app/globals/components-reveal.css) on the content column of a `_site` page (`'site'`)
 * or on the whole document of a full-screen route (`'app'`), then removes it. Never under Still: it checks itself, so
 * no caller (RoutePending, the pending columns, the swap reveal) can forget to.
 *
 * One fade per arrival. The page fade starts at 40% rather than 0, so the frame that swaps the old page out is never
 * blank; and content inside the new page that would run its own `arrive` fade while the page fades (a section that
 * replaced its skeleton while the route loaded, an `ArrivalSuspense` that resolved, an image that loaded in the
 * window) is stood down, so two opacity fades never multiply over the same pixels. The swap reveal stands down for the
 * column for the same window. Content that arrives after the page's fade has run fades on its own, as M9 says.
 *
 * `'held'` is a `_site` page whose pending view drew the page's own chrome (its title, its tab strip) with a skeleton
 * only under it (components/feed/StudyPending.tsx, components/ui/RoutePending.tsx `HeldBodyPending`). That chrome was on
 * screen through the load, so it stays put: only what replaced the skeleton takes the fade. The column's held parts
 * are `.page-heading` and anything marked `data-route-held`; every other branch beside them takes the fade, as a whole.
 *
 * A held pending view reached from another place is that place's first frame, so the place's fade runs when it appears
 * (`pendingPlaceArrives`), and the page that replaces it is `'held'`, not a second `'site'` fade: the shell's own fade
 * on a change of place (`placeShown`) stands down for a place whose pending view already arrived.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { DURATION } from '@/lib/motion';
import { stripUrlLocale } from '@/lib/i18n/url-locale';

/**
 * Content that brings its own M9 fade, below the column's direct children (which take the page's one fade): the
 * `arrive` class, an `ArrivalSuspense` group, and an image the media reveal fades in once it loads
 * (app/globals/page-motion.css).
 */
const INNER_ARRIVAL = ":scope > * .arrive, :scope > * .arrive-group > *, :scope > * img[data-loaded='reveal']";
/** What a pending view drew as the page's own, and so does not fade when the page replaces it (`'held'`). */
export const HELD = '.page-heading, [data-route-held]';
/** The class that gives a part of a `'held'` arrival the page's fade (app/globals/components-reveal.css). */
export const ARRIVE_PART = 'route-arrive-part';
/** Longer than the 160 ms fade: removing the attribute mid-animation would cut it short. */
const WINDOW_MS = 320;
const FADE_MS = DURATION.overlay * 1000;

let windowTimer: ReturnType<typeof setTimeout> | undefined;
let watchTimer: ReturnType<typeof setTimeout> | undefined;
let watcher: MutationObserver | undefined;

function standDown(scope: Element) {
  for (const el of scope.querySelectorAll<HTMLElement>(INNER_ARRIVAL)) {
    if (!el.classList?.contains(ARRIVE_PART)) el.style.animation = 'none';
  }
}

/**
 * The branches of `scope` that hold no held chrome: walking down from the column, a held element is skipped, a branch
 * with held chrome inside it is split into its children, and any other branch is one part. A column with no held
 * chrome at all is its own children, as a `'site'` arrival fades them.
 */
export function arrivingParts(scope: Element): Element[] {
  const parts: Element[] = [];
  const walk = (el: Element) => {
    for (const child of Array.from(el.children)) {
      if (child.matches(HELD)) continue;
      if (child.querySelector(HELD)) walk(child);
      else parts.push(child);
    }
  };
  walk(scope);
  return parts;
}

let parts: Element[] = [];
function clearParts() {
  for (const el of parts) el.classList.remove(ARRIVE_PART);
  parts = [];
}

export function markRouteArrival(kind: 'site' | 'app' | 'held') {
  if (typeof document === 'undefined' || motionStill()) return;
  const root = document.documentElement;
  root.dataset.routeArrival = kind;
  // After the commit has inserted the page (a pending page's cleanup runs before the insertion) and before the frame
  // computes style, so the inner fades never start.
  queueMicrotask(() => {
    const scope = kind === 'app' ? document.body : document.getElementById('main-content');
    if (!scope) return;
    if (kind === 'held') {
      clearParts();
      parts = arrivingParts(scope);
      for (const el of parts) el.classList.add(ARRIVE_PART);
    }
    standDown(scope);
    // And while the page's fade runs, whatever arrives inside it (a mutation observer's callback also runs before the
    // frame paints, so a late `.arrive` never shows a frame of its own fade).
    watcher?.disconnect();
    clearTimeout(watchTimer);
    if (typeof MutationObserver === 'undefined') return;
    watcher = new MutationObserver(() => standDown(scope));
    watcher.observe(scope, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['class', 'data-loaded'],
    });
    watchTimer = setTimeout(() => {
      watcher?.disconnect();
      watcher = undefined;
    }, FADE_MS);
  });
  clearTimeout(windowTimer);
  windowTimer = setTimeout(() => {
    delete root.dataset.routeArrival;
    clearParts();
  }, WINDOW_MS);
}

/** The top-level place a path is in (`/explore/games` and `/explore` are one place, `/u/marta` another). */
export function placeOf(pathname: string): string {
  return pathname.split('/')[1] ?? '';
}

/** The place the shell last drew, and a place whose held pending view is on screen ahead of its page. */
let shownPlace: string | undefined;
let pendingPlace: string | undefined;

/**
 * The shell's rendered place (components/shell/ShellEffects.tsx). True when that place's pending view already arrived
 * and took the place's fade, so the shell does not fade the page a second time.
 */
export function placeShown(place: string): boolean {
  const arrived = pendingPlace === place;
  shownPlace = place;
  pendingPlace = undefined;
  return arrived;
}

/** A held pending view appears: from another place it is that place arriving, and takes the place's one fade. */
export function pendingPlaceArrives(place: string) {
  if (shownPlace === undefined || shownPlace === place) return;
  pendingPlace = place;
  markRouteArrival('site');
}

/**
 * A held pending view goes. Its page replaces it (`'held'`); a navigation that went elsewhere instead (the address no
 * longer in its place) leaves no claim behind for a later arrival there.
 */
export function pendingPlaceLeaves(place: string) {
  if (typeof location !== 'undefined' && placeOf(stripUrlLocale(location.pathname)) !== place) pendingPlace = undefined;
  markRouteArrival('held');
}
