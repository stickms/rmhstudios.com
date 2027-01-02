/**
 * The sitemap route registry — what is discoverable, and what deliberately isn't.
 *
 * Every page route on the site is classified here exactly once, and
 * `lib/__tests__/sitemap-coverage.test.ts` fails the build when a route exists
 * that `lib/sitemap/` doesn't mention. That gate is the whole point: the previous
 * sitemap was a hand-written list of fourteen paths that nobody revisited as the
 * site grew, so it drifted into advertising `/games` and `/apps` (routes that do
 * not exist — both 404), `/blog` and `/user-builds` (both redirect), while
 * omitting user profiles, posts, vibe pages, communities and ~60 static pages
 * entirely. A list that can silently go stale will.
 *
 * Client-safe: no database, no `node:*`. The DB-backed halves live in
 * `lib/sitemap.server.ts`.
 */

export {
  electionsSitemapEntry,
  STATIC_ROUTES,
  catalogRoutes,
  withLocalizedUrls,
  type SitemapEntry,
} from './sitemap/routes';
export { EXCLUDED_ROUTES } from './sitemap/unlisted';
export { SITEMAP_SECTION_NAMES, DYNAMIC_ROUTES, type SitemapSectionName } from './sitemap/dynamic';
export {
  SITEMAP_CHUNK_SIZE,
  URLSET_OPEN,
  URLSET_CLOSE,
  renderUrlEntry,
  renderUrlset,
  renderSitemapIndex,
  parseChunkName,
  chunkPath,
} from './sitemap/xml';
