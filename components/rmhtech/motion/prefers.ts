import { useSyncExternalStore } from 'react';
import { motionStill } from '@/lib/appearance/prefs';

/** True under the site's Still motion setting. Always false on the server. */
export function prefersReducedMotion(): boolean {
  return motionStill();
}

/**
 * Where a pinned scene may pin: room for a whole step on one screen (callers check
 * Still too). Smaller screens and Still keep the stacked server layout.
 */
export const PIN_QUERY = '(min-width: 900px) and (min-height: 640px)';

/**
 * True while stillness is wanted: the Globe motion setting Still (`html[data-jelly-motion='still']`, `motionStill()`). The appearance store can set the attribute after hydration, so this follows it with a
 * MutationObserver rather than reading it once at mount. False on the server.
 */
export function useStill(): boolean {
  return useSyncExternalStore(subscribeStill, readStill, () => false);
}
function readStill(): boolean {
  return motionStill();
}
function subscribeStill(onChange: () => void): () => void {
  if (typeof window === 'undefined') return () => {};
  const mo = new MutationObserver(onChange);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
  return () => mo.disconnect();
}
