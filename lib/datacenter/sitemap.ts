/**
 * The sitemap entries for RMH Datacenter's six campus pages (`/rmh-datacenter/facilities/$campus`). Read by the
 * `pages` section in `lib/sitemap.server.ts`, like RMH PMC's umbrellas: the list is checked-in (`CAMPUS_IDS`), not the
 * database. The microsite's fixed pages come from `lib/verticals.ts`.
 */
import { CAMPUS_IDS } from './campus-ids';

export interface DatacenterSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function datacenterSitemapRoutes(): DatacenterSitemapEntry[] {
  return CAMPUS_IDS.map((id) => ({ loc: `/rmh-datacenter/facilities/${id}`, changefreq: 'monthly', priority: 0.4 }));
}
