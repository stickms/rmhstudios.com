import { useEffect, useLayoutEffect } from 'react';
import { prefersReducedMotion } from './prefers';

/** Elements that rise into place, and ornaments whose strokes draw in, as they enter. */
export const REVEAL_SELECTOR = '[data-rr-rise], [data-rr-draw]';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/**
 * Arms the site's entrance motion: `[data-rr-rise]` blocks rise and
 * `[data-rr-draw]` ornaments draw their strokes (pathLength 1, in CSS) the first
 * time they come into view.
 *
 * Server HTML and a visit without scripts show everything finished: the hidden
 * start states only apply under `.rr-root[data-armed]`, which this sets. Anything
 * already on screen is marked done before the browser paints (a layout effect,
 * and a MutationObserver, whose callback runs before rendering, for pages that
 * arrive later), so nothing above the fold blinks out and back. Reduced motion
 * never arms.
 */
export function useReveals(root: HTMLElement | null): void {
  useIsoLayoutEffect(() => {
    if (!root || prefersReducedMotion() || typeof IntersectionObserver !== 'function') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          (entry.target as HTMLElement).dataset.rrIn = '1';
          io.unobserve(entry.target);
        }
      },
      { rootMargin: '0px 0px -6% 0px' },
    );
    const place = () => {
      const vh = window.innerHeight;
      for (const el of root.querySelectorAll<HTMLElement>(REVEAL_SELECTOR)) {
        if (el.dataset.rrIn || el.dataset.rrSeen) continue;
        el.dataset.rrSeen = '1';
        const r = el.getBoundingClientRect();
        if (r.top < vh && r.bottom > 0) el.dataset.rrIn = 'now';
        else io.observe(el);
      }
    };
    place();
    root.dataset.armed = '1';
    const mo = new MutationObserver(place);
    mo.observe(root, { childList: true, subtree: true });
    return () => {
      io.disconnect();
      mo.disconnect();
      delete root.dataset.armed;
    };
  }, [root]);
}
