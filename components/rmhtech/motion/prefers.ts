import { useSyncExternalStore } from 'react';
import { motionStill } from '@/lib/appearance/prefs';

/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: room for a whole step on one screen, and motion
 * allowed. Smaller screens and reduced motion keep the stacked server layout.
 */
export const PIN_QUERY = '(min-width: 900px) and (min-height: 640px) and (prefers-reduced-motion: no-preference)';

/**
 * True while stillness is wanted: reduced motion, or the Globe motion setting Still (`html[data-jelly-motion='still']`,
 * `motionStill()`). The appearance store can set the attribute after hydration, so this follows it with a
 * MutationObserver rather than reading it once at mount. False on the server.
 */
export function useStill(): boolean {
  return useSyncExternalStore(subscribeStill, readStill, () => false);
}
function readStill(): boolean {
  return prefersReducedMotion() || motionStill();
}
function subscribeStill(onChange: () => void): () => void {
  if (typeof window === 'undefined') return () => {};
  const mo = new MutationObserver(onChange);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
  const mq = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  mq?.addEventListener('change', onChange);
  return () => {
    mo.disconnect();
    mq?.removeEventListener('change', onChange);
  };
}
