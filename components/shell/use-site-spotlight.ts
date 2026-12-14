import { useEffect } from 'react';

/**
 * Orbit's pointer light on every site page (orbit-signature.css, mark 4): a post, a card, a list row or a store tile
 * under a fine pointer takes a soft accent light at the pointer. Home's own cards (`[data-home-spot]`,
 * components/home/use-spotlight.ts) keep their light and rim and are left alone here.
 *
 * One delegated `pointermove` listener on the document, mouse only. It writes `--spot-x` and `--spot-y` on the one
 * element under the pointer and sets its `data-spot` to `hot` (and to `cool` when the pointer leaves, so the light
 * fades out). No frame loop, no layout read but that element's own rect, nothing at rest. Under Still the light still
 * follows: it is light, not motion.
 */
export const SPOT_SELECTOR = [
  '.lq-post',
  "[data-slot='card']",
  "[data-slot='list-row']",
  "[data-slot='product-tile']",
].join(', ');

export function useSiteSpotlight() {
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const fine = window.matchMedia('(hover: hover) and (pointer: fine)');
    let hot: HTMLElement | null = null;

    const cool = () => {
      if (hot) hot.dataset.spot = 'cool';
      hot = null;
    };
    const onMove = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse' || !fine.matches) return;
      const target = e.target as Element | null;
      const el = target?.closest<HTMLElement>(SPOT_SELECTOR) ?? null;
      if (el !== hot) cool();
      if (!el || el.closest('[data-home-spot], .app-route') || !el.closest('.site-shell')) return;
      hot = el;
      const r = el.getBoundingClientRect();
      el.style.setProperty('--spot-x', `${(e.clientX - r.left).toFixed(0)}px`);
      el.style.setProperty('--spot-y', `${(e.clientY - r.top).toFixed(0)}px`);
      el.dataset.spot = 'hot';
    };
    document.addEventListener('pointermove', onMove, { passive: true });
    document.documentElement.addEventListener('pointerleave', cool);
    return () => {
      document.removeEventListener('pointermove', onMove);
      document.documentElement.removeEventListener('pointerleave', cool);
    };
  }, []);
}
