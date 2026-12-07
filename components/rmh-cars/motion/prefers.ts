/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a scene may pin and scrub: a screen tall enough to hold the whole scene,
 * and motion allowed. Below it every pinned scene is a plain stacked section.
 */
export const PIN_QUERY = '(min-width: 768px) and (min-height: 640px) and (prefers-reduced-motion: no-preference)';

/** Motion allowed at any size: draw-ins, rises, wheel turns. */
export const MOTION_QUERY = '(prefers-reduced-motion: no-preference)';

/** Motion allowed but no room to pin: the complement of `PIN_QUERY` for motion-allowed visitors. */
export const STACK_QUERY =
  '(prefers-reduced-motion: no-preference) and (max-width: 767px), (prefers-reduced-motion: no-preference) and (max-height: 639px)';
