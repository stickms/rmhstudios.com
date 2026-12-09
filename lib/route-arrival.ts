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
 */
import { motionStill } from '@/lib/appearance/prefs';
import { DURATION } from '@/lib/motion';

/**
 * Content that brings its own M9 fade, below the column's direct children (which take the page's one fade): the
 * `arrive` class, an `ArrivalSuspense` group, and an image the media reveal fades in once it loads
 * (app/globals/page-motion.css).
 */
const INNER_ARRIVAL = ":scope > * .arrive, :scope > * .arrive-group > *, :scope > * img[data-loaded='reveal']";
/** Longer than the 160 ms fade: removing the attribute mid-animation would cut it short. */
const WINDOW_MS = 320;
const FADE_MS = DURATION.overlay * 1000;

let windowTimer: ReturnType<typeof setTimeout> | undefined;
let watchTimer: ReturnType<typeof setTimeout> | undefined;
let watcher: MutationObserver | undefined;

function standDown(scope: Element) {
  for (const el of scope.querySelectorAll<HTMLElement>(INNER_ARRIVAL)) el.style.animation = 'none';
}

export function markRouteArrival(kind: 'site' | 'app') {
  if (typeof document === 'undefined' || motionStill()) return;
  const root = document.documentElement;
  root.dataset.routeArrival = kind;
  // After the commit has inserted the page (a pending page's cleanup runs before the insertion) and before the frame
  // computes style, so the inner fades never start.
  queueMicrotask(() => {
    const scope = kind === 'site' ? document.getElementById('main-content') : document.body;
    if (!scope) return;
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
  }, WINDOW_MS);
}
