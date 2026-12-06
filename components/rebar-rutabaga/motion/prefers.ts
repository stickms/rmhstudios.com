/** True when the guest asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a scene may pin and scrub: a screen tall and wide enough to hold the
 * whole tableau, and motion allowed. Everywhere else the scene is laid out
 * still, in its finished state, and scrolls like the rest of the page.
 */
export const PIN_QUERY = '(min-width: 768px) and (min-height: 620px) and (prefers-reduced-motion: no-preference)';
