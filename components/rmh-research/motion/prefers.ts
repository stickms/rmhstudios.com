/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: a screen with room for one step, and motion
 * allowed. Below it the scene stays in flow mode (every step stacked, every
 * figure drawn), which is also the server and reduced-motion layout.
 */
export const PIN_QUERY = '(min-width: 768px) and (min-height: 620px) and (prefers-reduced-motion: no-preference)';

/** For a scene whose content is written to fit a phone screen (the frontispiece). */
export const PIN_ANY_QUERY = '(min-height: 520px) and (prefers-reduced-motion: no-preference)';
