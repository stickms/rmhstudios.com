/**
 * Pause the CSS animations of the Rebar & Rutabaga page bands that are well off screen.
 *
 * Every maximalist page keeps 130 to 260 CSS animations running (spec: "a majority of the page moving at all times").
 * Chrome keeps ticking an animation the reader cannot see, and on the home page that cost was most of a scroll's frame
 * budget: measured on the production build at 1280px, pausing the bands outside the viewport (plus a 300px margin, so
 * a band is moving again before it shows) took the scroll's long tasks from about 1.4 s to about 0.1 to 0.6 s.
 *
 * A band is a top-level `section`, `header` or `footer` inside the shell (one not nested in another band), and so is
 * each piece of the shell between bands that holds none (Cellar's ticker sat between two bands, unpaused 4,600px
 * above the viewport, and its loop alone asked for a main frame every frame). It gets `data-rr-off` while it is out
 * of range, and `rebar-rutabaga.css` pauses everything inside it. Scroll-driven
 * animations in a paused band hold their frame, and the margin lets them catch up before the band is seen. Under
 * the Still tier nothing runs, so nothing is observed.
 *
 * A nested element with `content-visibility: auto` is watched too. Chrome skips its subtree once it is off screen, and
 * an animation in a skipped subtree cannot run on the compositor, so it ticked the main thread every frame (measured
 * on Reservations: one loop in the skipped margin section, 60 main frames a second at rest). Paused, it costs nothing,
 * and it is skipped only when it is already out of sight.
 */
import { useEffect, type RefObject } from 'react';
import { useRouterState } from '@tanstack/react-router';
import type { MotionTier } from './useLiveLoop';

const BAND = 'section, header, footer';

export function useOffscreenPause(root: RefObject<HTMLElement | null>, tier: MotionTier): void {
  const path = useRouterState({ select: (s) => s.location.pathname });
  useEffect(() => {
    const el = root.current;
    if (!el || tier === 'still' || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) e.target.toggleAttribute('data-rr-off', !e.isIntersecting);
      },
      { rootMargin: '300px 0px' },
    );
    const watched: Element[] = [];
    // after the page has painted, so the bands exist and the first answer is about where they really are
    const id = window.setTimeout(() => {
      const watch = (node: Element) => {
        io.observe(node);
        watched.push(node);
      };
      // A band much taller than the screen is watched in pieces too, down to pieces no taller than two screens: while
      // any of it is in view the band runs, and Rooms' first room card, 4,000px above the viewport in the same
      // section as the card on screen, kept its twinkling stars running (SVG shapes, restyled in every main frame,
      // whose layout change asked for the next: 20 main frames a second at rest).
      const tall = (node: Element) => node.getBoundingClientRect().height > window.innerHeight * 2;
      const pieces = (node: Element) => {
        for (const child of node.children) {
          if (getComputedStyle(child).display === 'contents') {
            pieces(child);
            continue;
          }
          watch(child);
          if (tall(child)) pieces(child);
        }
      };
      // Cover the shell: a band is watched whole, and so is every piece between bands that holds none (a ticker, a
      // tear, a divider). Only a wrapper of bands is looked inside.
      const cover = (node: Element) => {
        for (const child of node.children) {
          // a box-less wrapper never intersects anything, so it would hold its children forever: look inside it
          if (getComputedStyle(child).display === 'contents') cover(child);
          else if (child.matches(BAND) || !child.querySelector(BAND)) {
            watch(child);
            if (tall(child)) pieces(child);
          } else cover(child);
        }
      };
      cover(el);
      const seen = new Set(watched);
      for (const box of el.querySelectorAll('*')) {
        if (seen.has(box) || getComputedStyle(box).contentVisibility !== 'auto') continue;
        io.observe(box);
        watched.push(box);
      }
    }, 0);
    return () => {
      window.clearTimeout(id);
      io.disconnect();
      for (const band of watched) band.removeAttribute('data-rr-off');
    };
  }, [root, tier, path]);
}
