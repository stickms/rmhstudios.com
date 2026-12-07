/**
 * The sitemap entries for RMH Elections' sub-pages (`/elections/$section`).
 * Read by the `pages` section in `lib/sitemap.server.ts`; the list is the
 * checked-in `ELECTION_SECTIONS`, not the database. `/elections` itself is
 * `electionsSitemapEntry()` in `lib/sitemap.ts`, promoted around election day.
 */
import { ELECTION_SECTIONS } from './site';

export interface ElectionsSitemapEntry {
  loc: string;
  changefreq: 'hourly' | 'weekly' | 'monthly';
  priority: number;
}

export function electionsSitemapRoutes(): ElectionsSitemapEntry[] {
  return ELECTION_SECTIONS.map((s) => ({
    loc: `/elections/${s}`,
    changefreq: s === 'methodology' ? 'monthly' : 'weekly',
    priority: s === 'methodology' ? 0.3 : 0.4,
  }));
}
