import { useEffect } from 'react';
import type { RefObject } from 'react';
import { isStill, useStill } from './still';

/** Wide enough to pin, motion allowed. Below it, or under reduced motion, the wall is a strip you swipe along. */
export const WALL_QUERY = '(min-width: 900px) and (min-height: 560px) and (prefers-reduced-motion: no-preference)';

/**
 * The mews wall. Everything here is behaviour on top of server HTML that already reads in full (every door open):
 *
 *  - Wide, motion allowed: the wall is `position: sticky` inside a run (`.mh-run`) one travel taller than the screen,
 *    and vertical scroll carries the doors sideways, 1px of travel for 1px of scroll. `--tx` moves the brick behind
 *    them. A passive scroll listener asks for one frame; the doors ease toward the scroll position (a 120 ms time
 *    constant, the scrub feel) and the frame loop ends as soon as they are within half a pixel of it. At rest, and
 *    whenever the wall is off screen or the tab hidden, nothing runs.
 *  - With a fine pointer as well, the doors close (`data-mode="lit"` on the wall) and the pointer is a lantern
 *    (`--lx`, `--ly`): the one door it lights (`.is-lit`) swings open. The pointer handler is attached only while the
 *    wall is on screen and the tab is visible. Keyboard focus on a door lights it and moves the lantern there, so a
 *    focused door is always open, and scrolls the door into view (Tab is never hidden by the travel).
 *  - Elsewhere (touch, narrow, Still) nothing closes and nothing is pinned.
 */
/** How quickly the doors catch the scroll position: the time constant of the ease, in ms. */
const SCRUB_MS = 120;

export function useWall(wall: RefObject<HTMLElement | null>, run: RefObject<HTMLElement | null>) {
  // Under Still (the Globe motion setting, or the OS preference) the wall is the swiped strip and nothing is pinned.
  const still = useStill();
  useEffect(() => {
    const root = wall.current;
    const runway = run.current;
    if (!root || !runway) return;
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
    // The lantern's two variables are written on the two layers that read them (the lit brick and the glow), never on
    // the wall: a variable on the wall would restyle every door in it on each frame. Reads come before writes, so a
    // frame never forces a second layout.
    const lights = Array.from(root.querySelectorAll<HTMLElement>('.mh-brick-lit, .mh-lamp'));
    const bricks = Array.from(root.querySelectorAll<HTMLElement>('.mh-brick'));
    const paint = () => {
      queued = 0;
      if (root.dataset.mode === 'lit') {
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
      }
      for (const el of lights) {
        el.style.setProperty('--lx', `${px}px`);
        el.style.setProperty('--ly', `${py}px`);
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
    let travelling = false;
    let dist = 0;
    let x = 0;
    let goal = 0;
    let frame = 0;
    let last = 0;
    let near = false;
    const sign = rtl ? 1 : -1;
    const measure = () => {
      dist = Math.max(0, track.scrollWidth - root.clientWidth + 48);
      runway.style.setProperty('--run', `${dist}px`);
    };
    const target = () => {
      const top = runway.getBoundingClientRect().top;
      return dist > 0 ? Math.min(1, Math.max(0, -top / dist)) * dist : 0;
    };
    const apply = () => {
      track.style.transform = `translate3d(${sign * x}px, 0, 0)`;
      for (const el of bricks) el.style.setProperty('--tx', `${sign * x}px`);
      schedule();
    };
    const step = (now: number) => {
      frame = 0;
      const dt = last ? Math.min(64, now - last) : 16;
      last = now;
      x += (goal - x) * (1 - Math.exp(-dt / SCRUB_MS));
      if (Math.abs(goal - x) < 0.5) x = goal;
      apply();
      if (x !== goal) frame = requestAnimationFrame(step);
      else last = 0;
    };
    const onScroll = () => {
      if (!near || document.hidden) return;
      goal = target();
      if (!frame && goal !== x) frame = requestAnimationFrame(step);
    };
    const jump = () => {
      goal = target();
      x = goal;
      apply();
    };
    const onResize = () => {
      measure();
      jump();
    };
    const runIo = new IntersectionObserver(([entry]) => {
      near = Boolean(entry?.isIntersecting);
      if (near) onScroll();
    });
    const toFocus = (e: FocusEvent) => {
      const el = (e.target as HTMLElement | null)?.closest<HTMLElement>('.mh-door');
      if (!el || dist <= 0) return;
      // The door's resting position inside the track, whatever the current travel.
      const left = rtl ? track.clientWidth - (el.offsetLeft + el.offsetWidth) : el.offsetLeft;
      const want = Math.min(dist, Math.max(0, left - (root.clientWidth - el.offsetWidth) / 2));
      const runTop = runway.getBoundingClientRect().top + window.scrollY;
      window.scrollTo({ top: runTop + want });
      jump();
    };
    const startTravel = () => {
      if (travelling || still || !motion.matches || isStill()) return;
      travelling = true;
      measure();
      jump();
      runIo.observe(runway);
      window.addEventListener('scroll', onScroll, { passive: true });
      window.addEventListener('resize', onResize, { passive: true });
      // Late fonts and the brick change the track's width.
      window.addEventListener('load', onResize, { once: true });
      root.addEventListener('focusin', toFocus);
    };
    const stopTravel = () => {
      if (!travelling) return;
      travelling = false;
      runIo.disconnect();
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onResize);
      window.removeEventListener('load', onResize);
      root.removeEventListener('focusin', toFocus);
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      last = 0;
      runway.style.removeProperty('--run');
      track.style.removeProperty('transform');
      for (const el of bricks) el.style.removeProperty('--tx');
    };
    const onMotion = () => (motion.matches ? startTravel() : stopTravel());
    startTravel();
    motion.addEventListener('change', onMotion);

    return () => {
      motion.removeEventListener('change', onMotion);
      stopTravel();
      if (queued) cancelAnimationFrame(queued);
      io.disconnect();
      document.removeEventListener('visibilitychange', attach);
      fine.removeEventListener('change', setMode);
      motion.removeEventListener('change', setMode);
      root.removeEventListener('focusin', lampToFocus);
      root.removeEventListener('pointermove', onMove);
      delete root.dataset.mode;
    };
  }, [wall, run, still]);
}
