/**
 * THE ARRIVAL HANDOFF (owner, 2026-12-14: "the supernova animation buffers a bit or lags? i think the site nav
 * interrupts our animations [...] update the nav router [...] to accommodate these animations").
 *
 * A navigation does its own work as the next page lands: the orbit turn (lib/orbit-transition.ts) runs as a view
 * transition, during which the page is shown as a picture and the router's update holds rendering; the departure's
 * swing is still clearing; and the sections a page defers (`DeferOnNavigate`) mount in a follow-up commit. A page that
 * opens with an entrance of its own (Explore's supernova) used to start it in the middle of all that, so its first
 * second played behind the turn and stalled on the commits.
 *
 * Two parts, one per side of the handoff:
 *  - the router side: a route that brings its own entrance says so (`staticData: { ownEntrance: true }`), and the
 *    orbit turn then only swings the old page away, over the new one, instead of swinging the new page in as well
 *    (`orbit-own`, orbit-signature.css);
 *  - the page side: `whenArrived()` resolves once the navigation has settled (no view transition running, no departure
 *    mark, then the browser's first idle moment), so the entrance starts on a quiet main thread and is seen whole.
 *
 * COST: one `matches()` a frame while a transition runs (it ends within ~0.5s), then one idle callback. Capped: it
 * resolves after `MAX_WAIT_MS` whatever is still running, so an entrance is never held hostage.
 */

declare module '@tanstack/react-router' {
  interface StaticDataRouteOption {
    /**
     * The page plays an entrance of its own when it arrives (it awaits `whenArrived()` from lib/route/arrival.ts), so
     * the orbit turn does not also swing it in: the old page swings away over it.
     */
    ownEntrance?: boolean;
  }
}

/** The longest an entrance waits for a navigation to settle. */
const MAX_WAIT_MS = 1500;
/** The longest it then waits for an idle moment. */
const IDLE_WAIT_MS = 300;

function transitionRunning(html: HTMLElement): boolean {
  if (html.hasAttribute('data-orbit-leaving')) return true;
  // A browser without the pseudo-class runs no typed transitions either (orbitTransitionsSupported).
  return CSS.supports('selector(:active-view-transition)') && html.matches(':active-view-transition');
}

/** Resolves when the navigation that brought this page has settled: see the file's comment. At once on the server. */
export function whenArrived(): Promise<void> {
  if (typeof window === 'undefined') return Promise.resolve();
  const html = document.documentElement;
  const start = performance.now();
  return new Promise((resolve) => {
    const idle = () => {
      const w = window as Window & {
        requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number;
      };
      if (typeof w.requestIdleCallback === 'function') w.requestIdleCallback(() => resolve(), { timeout: IDLE_WAIT_MS });
      else window.setTimeout(resolve, 50);
    };
    const tick = () => {
      if (transitionRunning(html) && performance.now() - start < MAX_WAIT_MS) {
        requestAnimationFrame(tick);
        return;
      }
      // One more frame, so the transition's last picture has given way to the live page, then the first idle moment.
      requestAnimationFrame(idle);
    };
    requestAnimationFrame(tick);
  });
}
