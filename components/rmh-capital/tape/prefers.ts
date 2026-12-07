/**
 * True when the visitor asked for reduced motion, in the system setting or in the site's own "Motion: Still"
 * setting (`html[data-jelly-motion='still']`). Always false on the server. Read it at the moment of acting, not once:
 * either setting can change while the page is open.
 */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  if (document.documentElement.dataset.jellyMotion === 'still') return true;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Where the home page sets its headline on one line: room for it, and a pointer that reads sideways. */
export const WIDE_QUERY = '(min-width: 820px) and (min-height: 560px)';

/** True when `query` matches now. False on the server. */
export function matches(query: string): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia(query).matches;
}

/**
 * `live` turns true just after the microsite first hydrates (set by the top bar), so a page can tell an in-site
 * arrival, which it may animate in, from a first load whose server HTML the reader is already looking at.
 */
export const session = { live: false };
