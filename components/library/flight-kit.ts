/**
 * The pieces the library's flights share (book-flight.ts, album-flight.ts): a flight is a body-level layer that carries
 * an object from the shelf into its viewer across the route change, timed with the Web Animations API on the site's
 * own curves.
 */
import { stripUrlLocale } from '@/lib/i18n/url-locale';

/** Reads a timing token (an `--ease-*` custom property) so the motion stays on the site's curves. */
export function ease(name: string, fallback = 'ease-out'): string {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}

/** Animation options that hold the first and last frames. */
export function timing(duration: number, delay: number, easing: string): KeyframeAnimationOptions {
  return { duration, delay, easing, fill: 'both' };
}

/** Resolves once every animation has finished or been cancelled (a cancelled one rejecting is expected). */
export async function settled(animations: readonly Animation[]): Promise<void> {
  await Promise.allSettled(animations.map((a) => a.finished));
}

/**
 * THE WAY BACK. A flight out of the library remembers the shelf it left (`leaveShelf`), so the closing flight can
 * return by the history entry it came from (`returnToShelf`): the router then restores the shelf's scroll, and the
 * thing closes onto the very slot it was taken from. Opened any other way (a shared link), it navigates to the
 * library instead.
 */
let shelf: { from: string; to: string } | null = null;

const here = () => `${stripUrlLocale(location.pathname)}${location.search}`;

/** Called by an opening flight just before it changes the route to `to` (a path). */
export function leaveShelf(to: string): void {
  shelf = { from: here(), to };
}

/** Go back to the shelf: back in history when this page was opened from it, else `fallback`. */
export function returnToShelf(fallback: () => unknown): void {
  if (shelf && shelf.to === location.pathname && shelf.from.startsWith('/library')) {
    shelf = null;
    window.history.back();
    return;
  }
  shelf = null;
  fallback();
}

/**
 * Wait for `selector` to be on the page and laid out (the shelf renders, and the router restores its scroll), for at
 * most `capMs`. One found but out of the window is scrolled into the middle of it at once, under the flight's opaque
 * ground, so the landing is seen. Null when it never appears.
 */
export function findOnShelf(selector: string, capMs = 1600): Promise<HTMLElement | null> {
  return new Promise((resolve) => {
    const started = performance.now();
    let last = '';
    let steady = 0;
    const look = () => {
      const el = document.querySelector<HTMLElement>(selector);
      const r = el?.getBoundingClientRect();
      if (el && r && r.width > 4) {
        const key = `${Math.round(r.left)},${Math.round(r.top)},${Math.round(r.width)}`;
        steady = key === last ? steady + 1 : 0;
        last = key;
        // Three frames in the same place: the page has laid out and its scroll is restored.
        if (steady >= 3) {
          if (r.bottom < 0 || r.top > window.innerHeight) el.scrollIntoView({ block: 'center', behavior: 'instant' });
          resolve(el);
          return;
        }
      }
      if (performance.now() - started > capMs) {
        resolve(el && r && r.width > 4 ? el : null);
        return;
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
}
