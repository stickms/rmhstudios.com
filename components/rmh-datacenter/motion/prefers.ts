/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: a screen with room for a whole step, and motion allowed. Below it (phones, short
 * windows) and under reduced motion the steps stay stacked as the server rendered them: nothing clipped, nothing hidden.
 */
export const PIN_QUERY = '(min-width: 900px) and (min-height: 620px) and (prefers-reduced-motion: no-preference)';

/** Motion allowed at any size: the query the stroke-draw and staged reveals run under. */
export const MOTION_QUERY = '(prefers-reduced-motion: no-preference)';
