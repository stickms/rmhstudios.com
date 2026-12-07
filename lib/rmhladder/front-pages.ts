/**
 * The public front pages served by `/rmhladder/$page` (the landing is `/rmhladder` itself). Kept free of imports:
 * the route file reads it at top level, and whatever a route touches outside its component lands in the entry
 * bundle every page loads.
 */
export const FRONT_PAGES = ['how-it-works', 'rungs', 'faq'] as const;
export type FrontPage = (typeof FRONT_PAGES)[number];

export function isFrontPage(slug: string): slug is FrontPage {
  return (FRONT_PAGES as readonly string[]).includes(slug);
}
