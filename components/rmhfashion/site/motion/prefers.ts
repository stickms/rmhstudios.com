/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: room for a whole scene on one screen, and motion allowed. Below it the
 * stacked server layout stays as it is (nothing clipped, nothing hidden).
 */
export const PIN_QUERY = '(min-width: 900px) and (min-height: 640px) and (prefers-reduced-motion: no-preference)';
