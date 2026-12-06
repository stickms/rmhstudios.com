/**
 * The sitemap entries for RMH PMC's five capability umbrellas
 * (`/rmh-pmc/capabilities/$id`). Read by the `pages` section in
 * `lib/sitemap.server.ts`, like the RMH Research catalogue: the list is
 * checked-in (`UMBRELLA_IDS`), not the database. The microsite's fixed pages
 * come from `lib/verticals.ts`.
 */
import { UMBRELLA_IDS } from './umbrellas';

export interface PmcSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function pmcSitemapRoutes(): PmcSitemapEntry[] {
  return UMBRELLA_IDS.map((id) => ({ loc: `/rmh-pmc/capabilities/${id}`, changefreq: 'monthly', priority: 0.4 }));
}
