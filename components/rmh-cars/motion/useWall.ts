import { useEffect } from 'react';
import type { RefObject } from 'react';
import { gsap, ScrollTrigger } from './gsap';

/** Wide enough to pin, motion allowed. Below it, or under reduced motion, the wall is a plain vertical list of doors. */
export const WALL_QUERY = '(min-width: 900px) and (min-height: 560px) and (prefers-reduced-motion: no-preference)';

/**
 * The mews wall: vertical scroll carries the pinned wall sideways (ScrollTrigger scrub, 0.4s smoothing), and a
 * lantern follows the pointer. Everything here is behaviour on top of server HTML that already reads in full:
 *
 *  - the lamp (`--lx`, `--ly` on the pin) is set by one rAF-throttled `pointermove` handler that is attached only
 *    while the wall is on screen and the tab is visible, and moves to the focused door on keyboard focus, so a focused
 *    door is always lit;
 *  - the sideways travel exists only under `WALL_QUERY`; keyboard focus on a door that is off screen scrolls the page
 *    to the place that brings it into view (nothing is hidden from Tab);
 *  - `--tx` (the travel in px) moves the brick behind with the doors.
 */
export function useWall(wall: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const root = wall.current;
    if (!root) return;
    const track = root.querySelector<HTMLElement>('.mh-track');
    if (!track) return;
    const rtl = getComputedStyle(root).direction === 'rtl';

    /* ── the lamp ── */
    let px = 0;
    let py = 0;
    let visible = false;
    let attached = false;
    const paint = () => {
      root.style.setProperty('--lx', `${px}px`);
      root.style.setProperty('--ly', `${py}px`);
    };
    const onMove = (e: PointerEvent) => {
      const r = root.getBoundingClientRect();
      px = e.clientX - r.left;
      py = e.clientY - r.top;
      paint();
    };
    const attach = () => {
      const want = visible && !document.hidden && window.matchMedia('(pointer: fine)').matches;
      if (want && !attached) {
        root.addEventListener('pointermove', onMove, { passive: true });
        attached = true;
      } else if (!want && attached) {
        root.removeEventListener('pointermove', onMove);
        attached = false;
      }
    };
    const io = new IntersectionObserver(([entry]) => {
      visible = Boolean(entry?.isIntersecting);
      attach();
    });
    io.observe(root);
    document.addEventListener('visibilitychange', attach);

    const lampToFocus = (e: FocusEvent) => {
      const el = (e.target as HTMLElement | null)?.closest<HTMLElement>('.mh-door, .mh-panel');
      if (!el) return;
      const r = el.getBoundingClientRect();
      const base = root.getBoundingClientRect();
      px = r.left - base.left + r.width / 2;
      py = r.top - base.top + Math.min(r.height / 2, base.height * 0.55);
      paint();
    };
    root.addEventListener('focusin', lampToFocus);

    /* ── the sideways travel ── */
    const mm = gsap.matchMedia();
    mm.add(WALL_QUERY, () => {
      const dist = () => Math.max(0, track.scrollWidth - root.clientWidth);
      const sign = rtl ? 1 : -1;
      const tween = gsap.to(track, {
        x: () => sign * dist(),
        ease: 'none',
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${dist()}`,
          pin: true,
          scrub: 0.4,
          anticipatePin: 1,
          invalidateOnRefresh: true,
          onUpdate: (self) => root.style.setProperty('--tx', `${sign * dist() * self.progress}px`),
        },
      });
      const st = tween.scrollTrigger!;
      const toFocus = (e: FocusEvent) => {
        const el = (e.target as HTMLElement | null)?.closest<HTMLElement>('.mh-door, .mh-panel');
        if (!el) return;
        const d = dist();
        if (d <= 0) return;
        // The element's resting position inside the track, whatever the current travel.
        const left = rtl ? track.clientWidth - (el.offsetLeft + el.offsetWidth) : el.offsetLeft;
        const want = Math.min(d, Math.max(0, left - (root.clientWidth - el.offsetWidth) / 2));
        window.scrollTo({ top: st.start + (want / d) * (st.end - st.start) });
      };
      root.addEventListener('focusin', toFocus);
      return () => {
        root.removeEventListener('focusin', toFocus);
        root.style.removeProperty('--tx');
      };
    });
    // Late fonts and the brick change the track's width.
    const refresh = () => ScrollTrigger.refresh();
    window.addEventListener('load', refresh, { once: true });

    return () => {
      window.removeEventListener('load', refresh);
      io.disconnect();
      document.removeEventListener('visibilitychange', attach);
      root.removeEventListener('focusin', lampToFocus);
      root.removeEventListener('pointermove', onMove);
      mm.revert();
    };
  }, [wall]);
}
