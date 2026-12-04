/**
 * The flyover's critical-path installer (O-16-9; under 700 B minified). `app/router.tsx` calls `installFlyover(router)`
 * beside `installChrome(router)`. It waits for idle (2 s timeout) or the first scroll, checks synchronously that the
 * page can fly, and only then loads the boot chunk. It imports nothing but the bridge (the surfaces table is checked in
 * `boot.ts`, V-24) and reads no storage but the failure flag.
 *
 * Re-checked on every `onResolved`: the bridge hears `route` first (a running engine looks again and stops with no
 * transition on a page that is not a surface, M8), then a page that passes the checks starts the engine or lets the
 * running one adopt it.
 *
 * Idle and scroll are armed only once the document has hydrated (`flyoverHydrated()`, called by the root route beside
 * `markDocumentHydrated()`). The engine appends its layers to the shell's host and tail, which React owns: done before
 * React has hydrated them, the extra children fail hydration (#418) and React re-renders the whole shell, replacing
 * `#main-content` and the surface under the engine. The browser goes idle while hydration waits for route chunks, so
 * idle alone is not "after hydration".
 */
import { emitFlyover } from '@/lib/flyover/bridge';

export interface FlyoverRouterLike {
  subscribe: (event: 'onResolved', fn: () => void) => unknown;
}

let arm: (() => void) | null = null;

/**
 * The root route's hydration commit: from now on the engine may touch the shell. The router (and so the installer)
 * always exists before the root renders, so this never comes first.
 */
export function flyoverHydrated(): void {
  arm?.();
}

export function installFlyover(router: FlyoverRouterLike): void {
  const w = window;
  const d = document;
  const html = d.documentElement;
  const go = (): void => {
    try {
      if (w.sessionStorage.getItem('rmh-flyover-failed')) return;
    } catch {
      /* storage blocked */
    }
    if (
      !html.hasAttribute('data-flyover') &&
      !html.classList.contains('app-route') &&
      d.querySelector('[data-flyover-surface]') &&
      w.CSS.supports('transform-style: preserve-3d')
    ) {
      void import('./boot').then((m) => m.bootFlyover());
    }
  };
  let started = false;
  const first = (): void => {
    if (started) return;
    started = true;
    go();
  };
  // Scroll is not cancelable, so the listener needs no `passive` flag; `once` drops it after the first scroll, and one
  // that idle beat finds `started` set and returns.
  // A second call (StrictMode's dev double effect) adds the same listener, which the browser ignores, and an idle beat
  // that finds `started` set.
  arm = () => {
    w.addEventListener('scroll', first, { once: true });
    if (w.requestIdleCallback) w.requestIdleCallback(first, { timeout: 2000 });
    else setTimeout(first, 200);
  };
  router.subscribe('onResolved', () => {
    emitFlyover('route');
    // After the new page has rendered: a page that did not exist at idle may now carry a marker.
    if (started) setTimeout(go, 100);
  });
}
