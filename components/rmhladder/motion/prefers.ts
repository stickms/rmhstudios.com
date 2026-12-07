/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: a screen with room for the whole scene, and motion allowed. Smaller screens and
 * reduced motion keep the stacked server layout (nothing clipped, nothing hidden).
 */
export const PIN_QUERY = '(min-width: 768px) and (min-height: 640px) and (prefers-reduced-motion: no-preference)';

/** Any screen with motion allowed: draw-ins and reveals, but no pins. */
export const MOTION_QUERY = '(prefers-reduced-motion: no-preference)';
