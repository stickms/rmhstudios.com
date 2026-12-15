import { motionStill } from '@/lib/appearance/prefs';
/** True under the site's Still motion setting. Always false on the server. */
export function prefersReducedMotion(): boolean {
  return motionStill();
}

/**
 * Where a scene may pin and scrub: a screen tall and wide enough to hold the
 * whole tableau (and motion allowed: callers check Still). Everywhere else the scene is laid out
 * still, in its finished state, and scrolls like the rest of the page.
 */
export const PIN_QUERY = '(min-width: 768px) and (min-height: 620px)';
