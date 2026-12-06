/**
 * True when the visitor asked for reduced motion, in the system setting or in
 * the site's own "Motion: Still" setting (`html[data-jelly-motion='still']`).
 * Always false on the server.
 */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  if (document.documentElement.dataset.jellyMotion === 'still') return true;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: room for the scene on one screen, and motion
 * allowed. Smaller screens and reduced motion keep the stacked server layout.
 */
export const PIN_QUERY = '(min-width: 820px) and (min-height: 620px) and (prefers-reduced-motion: no-preference)';
