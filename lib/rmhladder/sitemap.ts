/**
 * The sitemap entries for RMH Ladder's public front pages (`/rmhladder/$page`). Read by the `pages` section in
 * `lib/sitemap.server.ts`, like RMH PMC's umbrellas: the list is checked-in (`FRONT_PAGES`), not the database. The
 * landing (`/rmhladder`) comes from the catalog and `/rmhladder/jobs` from `STATIC_ROUTES`.
 */
import { FRONT_PAGES } from './front-pages';

export interface LadderSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function ladderSitemapRoutes(): LadderSitemapEntry[] {
  return FRONT_PAGES.map((page) => ({ loc: `/rmhladder/${page}`, changefreq: 'monthly', priority: 0.5 }));
}
