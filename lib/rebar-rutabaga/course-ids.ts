/**
 * The nine course ids in running order: the allow-list for
 * `/rebar-rutabaga/menu/$course` and the list the sitemap reads.
 *
 * Kept apart from `menu.ts` on purpose. A route's `beforeLoad` and `head()` run
 * from the entry bundle every page loads, and `menu.ts` computes the globe's
 * anchors at import time (`lib/globe`), which no page but the menu needs.
 * `components/rebar-rutabaga/__tests__/data.test.ts` holds this list to `COURSES`.
 */
export const COURSE_IDS = [
  'birch-caviar',
  'rye-espuma',
  'oyster-reverse',
  'rutabaga-400',
  'cod-nitro',
  'marrow-pearls',
  'reindeer-smoke',
  'cloudberry-frozen',
  'gravel',
] as const;

export type CourseId = (typeof COURSE_IDS)[number];

export function isCourseId(value: string): value is CourseId {
  return (COURSE_IDS as readonly string[]).includes(value);
}

/** The sitemap entries for the nine course pages (the `pages` section, lib/sitemap.server.ts). */
export function rebarSitemapRoutes(): { loc: string; changefreq: 'monthly'; priority: number }[] {
  return COURSE_IDS.map((id) => ({ loc: `/rebar-rutabaga/menu/${id}`, changefreq: 'monthly', priority: 0.4 }));
}
