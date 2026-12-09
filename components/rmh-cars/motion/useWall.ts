import { useEffect } from 'react';
import type { RefObject } from 'react';
import { isStill, useStill } from './still';

/** Wide enough to pin, motion allowed. Below it, or under reduced motion, the wall is a strip you swipe along. */
export const WALL_QUERY = '(min-width: 900px) and (min-height: 560px) and (prefers-reduced-motion: no-preference)';

/**
 * The mews wall. Everything here is behaviour on top of server HTML that already reads in full (every door open):
 *
 *  - Wide, motion allowed: vertical scroll carries the wall's doors sideways (ScrollTrigger scrub, pinned), and `--tx`
 *    moves the brick behind them.
 *  - With a fine pointer as well, the doors close (`data-mode="lit"` on the wall) and the pointer is a lantern
 *    (`--lx`, `--ly`): the one door it lights (`.is-lit`) swings open. The pointer handler is attached only while the
 *    wall is on screen and the tab is visible. Keyboard focus on a door lights it and moves the lantern there, so a
 *    focused door is always open, and scrolls the door into view (Tab is never hidden by the travel).
 *  - Elsewhere (touch, narrow, reduced motion) nothing closes and nothing is pinned.
 */
/**
 * Set once the wall switched ScrollTrigger off (module scope: the plugin is registered once). It resolves two frames
 * later, when the plugin's frame loop has seen the switch and ended: enabling it before then would leave that loop
 * running beside a new one.
 */
let switchedOff: Promise<void> | null = null;
const switchOff = (st: { getAll(): unknown[]; disable(): void }) => {
  if (st.getAll().length > 0) return;
  st.disable();
  switchedOff = new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
};

export function useWall(wall: RefObject<HTMLElement | null>) {
  // Under Still (the Globe motion setting, or the OS preference) the wall is the swiped strip and nothing is pinned.
  const still = useStill();
  useEffect(() => {
    const root = wall.current;
    if (!root) return;
    const track = root.querySelector<HTMLElement>('.mh-doors');
    if (!track) return;
    const doors = Array.from(root.querySelectorAll<HTMLElement>('.mh-door'));
    const rtl = getComputedStyle(root).direction === 'rtl';
    const fine = window.matchMedia('(pointer: fine)');
    const motion = window.matchMedia(WALL_QUERY);

    /* ── the lantern and the lit door ── */
    let px = root.clientWidth * 0.32;
    let py = root.clientHeight * 0.5;
    let lit: HTMLElement | null = null;
    let visible = false;
    let attached = false;
    let queued = 0;
    const paint = () => {
      queued = 0;
      root.style.setProperty('--lx', `${px}px`);
      root.style.setProperty('--ly', `${py}px`);
      if (root.dataset.mode !== 'lit') return;
      const base = root.getBoundingClientRect();
      let best: HTMLElement | null = null;
      let bestD = Infinity;
      for (const d of doors) {
        const r = d.getBoundingClientRect();
        const cx = r.left - base.left + r.width / 2;
        const dist = Math.abs(cx - px) - r.width / 2;
        if (dist < bestD) {
          bestD = dist;
          best = d;
        }
      }
      if (best !== lit) {
        lit?.classList.remove('is-lit');
        best?.classList.add('is-lit');
        lit = best;
      }
    };
    const schedule = () => {
      if (!queued) queued = requestAnimationFrame(paint);
    };
    const onMove = (e: PointerEvent) => {
      const r = root.getBoundingClientRect();
      px = e.clientX - r.left;
      py = e.clientY - r.top;
      schedule();
    };
    const attach = () => {
      const want = visible && !document.hidden && fine.matches;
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

    const setMode = () => {
      if (fine.matches && motion.matches && !still) {
        root.dataset.mode = 'lit';
        paint();
      } else {
        delete root.dataset.mode;
        lit?.classList.remove('is-lit');
        lit = null;
      }
      attach();
    };
    setMode();
    fine.addEventListener('change', setMode);
    motion.addEventListener('change', setMode);

    const lampToFocus = (e: FocusEvent) => {
      const el = (e.target as HTMLElement | null)?.closest<HTMLElement>('.mh-door');
      if (!el) return;
      const r = el.getBoundingClientRect();
      const base = root.getBoundingClientRect();
      px = r.left - base.left + r.width / 2;
      py = r.top - base.top + r.height / 2;
      schedule();
    };
    root.addEventListener('focusin', lampToFocus);

    /* ── the sideways travel ── */
    // GSAP and ScrollTrigger load only here, only when the wall can travel: ScrollTrigger runs a frame loop for as long
    // as it is enabled, so it never loads on the other Cars pages, on a narrow screen or under Still, and it is
    // switched off again when the wall goes away.
    let cancelled = false;
    let teardown: (() => void) | null = null;
    const startTravel = async () => {
      if (still || teardown || !motion.matches || isStill()) return;
      const { gsap, ScrollTrigger } = await import('./gsap');
      if (cancelled || teardown) {
        // Still arrived while the module loaded (the setting is stamped on <html> after hydration): registering the
        // plugin started its loop, so stop it again.
        switchOff(ScrollTrigger);
        return;
      }
      // Enable again only if this hook switched it off: enable() on a running ScrollTrigger starts a second loop.
      if (switchedOff) {
        const off = switchedOff;
        await off;
        if (cancelled || teardown) return;
        if (switchedOff === off) {
          switchedOff = null;
          ScrollTrigger.enable();
        }
      }
      const mm = gsap.matchMedia();
      mm.add(WALL_QUERY, () => {
        const dist = () => Math.max(0, track.scrollWidth - root.clientWidth + 48);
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
            onUpdate: (self) => {
              root.style.setProperty('--tx', `${sign * dist() * self.progress}px`);
              schedule();
            },
          },
        });
        const st = tween.scrollTrigger!;
        const toFocus = (e: FocusEvent) => {
          const el = (e.target as HTMLElement | null)?.closest<HTMLElement>('.mh-door');
          if (!el) return;
          const d = dist();
          if (d <= 0) return;
          // The door's resting position inside the track, whatever the current travel.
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
      teardown = () => {
        window.removeEventListener('load', refresh);
        mm.revert();
        switchOff(ScrollTrigger);
      };
    };
    void startTravel();
    motion.addEventListener('change', startTravel);

    return () => {
      cancelled = true;
      motion.removeEventListener('change', startTravel);
      teardown?.();
      if (queued) cancelAnimationFrame(queued);
      io.disconnect();
      document.removeEventListener('visibilitychange', attach);
      fine.removeEventListener('change', setMode);
      motion.removeEventListener('change', setMode);
      root.removeEventListener('focusin', lampToFocus);
      root.removeEventListener('pointermove', onMove);
      delete root.dataset.mode;
    };
  }, [wall, still]);
}
