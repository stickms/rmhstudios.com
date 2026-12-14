import { useEffect, type RefObject } from 'react';
import { motionStill } from '@/lib/appearance/prefs';

/**
 * Orbit's pointer spotlight (docs: the Orbit spec, "Hover"): a card under the pointer gets a soft light at the pointer
 * and a 1.5px rim that brightens near it (home-orbit.css, `[data-home-spot]`). A game's PICTURE (`[data-home-tilt]` inside
 * the card) also leans toward the pointer, at most {@link TILT_MAX_DEG} degrees; nothing that holds text ever tilts.
 *
 * One delegated `pointermove` listener on the Home root, fine pointers only. It writes four custom properties on the
 * card under the pointer and nothing else: no frame loop, no layout read but that card's own rect, and it does nothing
 * at rest. Under Still or reduced motion the light still follows (it is not motion), the tilt does not.
 */
export const TILT_MAX_DEG = 4;

export function useSpotlight(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const host = root.current;
    if (!host || typeof window === 'undefined') return;
    const fine = window.matchMedia('(hover: hover) and (pointer: fine)');
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)');
    let hot: HTMLElement | null = null;

    const cool = (el: HTMLElement) => {
      el.removeAttribute('data-hot');
      const art = el.querySelector<HTMLElement>('[data-home-tilt]');
      art?.style.removeProperty('--home-rx');
      art?.style.removeProperty('--home-ry');
    };
    const onMove = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse' || !fine.matches) return;
      const el = (e.target as Element | null)?.closest<HTMLElement>('[data-home-spot]') ?? null;
      if (hot && hot !== el) cool(hot);
      hot = el;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width;
      const y = (e.clientY - r.top) / r.height;
      el.style.setProperty('--home-mx', `${(x * 100).toFixed(1)}%`);
      el.style.setProperty('--home-my', `${(y * 100).toFixed(1)}%`);
      el.setAttribute('data-hot', '');
      const art = el.querySelector<HTMLElement>('[data-home-tilt]');
      if (art && !motionStill() && !reduce.matches) {
        art.style.setProperty('--home-rx', `${((0.5 - y) * 2 * TILT_MAX_DEG).toFixed(2)}deg`);
        art.style.setProperty('--home-ry', `${((x - 0.5) * 2 * TILT_MAX_DEG).toFixed(2)}deg`);
      }
    };
    const onLeave = () => {
      if (hot) cool(hot);
      hot = null;
    };
    host.addEventListener('pointermove', onMove, { passive: true });
    host.addEventListener('pointerleave', onLeave);
    return () => {
      host.removeEventListener('pointermove', onMove);
      host.removeEventListener('pointerleave', onLeave);
    };
  }, [root]);
}
