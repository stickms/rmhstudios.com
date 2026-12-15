/**
 * The house spot on the front page. A beam is two CSS variables (`--sx`, `--sy`, percentages of a lit figure) that
 * a mask and a glow read; the server HTML parks it on the figure, so the first screen is lit with no script.
 *
 * - Pointer: the beam follows it across every `[data-spot]` inside the scene.
 * - Touch: the finger drags it (the figure allows vertical scroll only; the scene's other drags are pointer events).
 * - Neither: as the figure crosses the screen the beam walks down it, from the head to the hem, on scroll.
 * - Keyboard: focusing a figure parks the beam at its middle (CSS lights the whole figure while it holds focus).
 *
 * Events only: nothing runs between them, nothing runs off-screen (the scroll walk skips figures that are not in
 * the viewport) and a hidden tab fires no events. Under reduced motion no listener is attached: the parked beam
 * stays where the server put it.
 */
import { useEffect } from 'react';
import type { RefObject } from 'react';
import { clamp } from '@/lib/core/math';
import { motionStill } from '@/lib/appearance/prefs';


export function useBeam(scene: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const root = scene.current;
    if (!root || typeof window === 'undefined') return;
    if (motionStill()) return;
    const figures = Array.from(root.querySelectorAll<HTMLElement>('[data-spot]'));
    if (!figures.length) return;

    let raf = 0;
    let lastPointer = 0;
    let pending: ((now: number) => void) | null = null;
    const schedule = (fn: () => void) => {
      pending = fn;
      if (!raf)
        raf = requestAnimationFrame(() => {
          raf = 0;
          const run = pending;
          pending = null;
          run?.(0);
        });
    };
    const set = (el: HTMLElement, x: number, y: number) => {
      el.style.setProperty('--sx', `${x.toFixed(1)}%`);
      el.style.setProperty('--sy', `${y.toFixed(1)}%`);
    };

    const onPointer = (e: PointerEvent) => {
      lastPointer = performance.now();
      const { clientX, clientY } = e;
      schedule(() => {
        for (const el of figures) {
          const r = el.getBoundingClientRect();
          if (r.bottom < 0 || r.top > window.innerHeight) continue;
          set(el, clamp(((clientX - r.left) / r.width) * 100, -20, 120), clamp(((clientY - r.top) / r.height) * 100, -20, 120));
        }
      });
    };

    const onScroll = () => {
      if (performance.now() - lastPointer < 1800) return;
      schedule(() => {
        const vh = window.innerHeight;
        for (const el of figures) {
          const r = el.getBoundingClientRect();
          if (r.bottom < 0 || r.top > vh) continue;
          const p = clamp((vh - r.top) / (vh + r.height), 0, 1);
          set(el, 42 + 16 * Math.sin(p * Math.PI * 2), 28 + 56 * p);
        }
      });
    };

    const onFocus = (e: FocusEvent) => {
      const el = (e.target as HTMLElement).closest<HTMLElement>('[data-spot]');
      if (el) set(el, 50, 46);
    };

    root.addEventListener('pointermove', onPointer, { passive: true });
    root.addEventListener('focusin', onFocus);
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      root.removeEventListener('pointermove', onPointer);
      root.removeEventListener('focusin', onFocus);
      window.removeEventListener('scroll', onScroll);
      if (raf) cancelAnimationFrame(raf);
    };
  }, [scene]);
}
