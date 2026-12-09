/**
 * The sitemap entries for RMH Capital's `$param` pages (its six businesses, its
 * five transactions, its two application pages and its letters and insights). Read by the `pages` section in
 * `lib/sitemap.server.ts`, like RMH PMC's umbrellas: the lists are checked in
 * (`./ids.ts`), not the database. The microsite's fixed pages come from
 * `lib/verticals.ts`.
 */
import { APPLY_TRACKS, BUSINESS_IDS, DEAL_IDS, INSIGHT_SLUGS } from './ids';

export interface CapitalSitemapEntry {
  loc: string;
  changefreq: 'monthly' | 'yearly';
  priority: number;
}

export function capitalSitemapRoutes(): CapitalSitemapEntry[] {
  return [
    ...BUSINESS_IDS.map((id) => ({
      loc: `/rmh-capital/businesses/${id}`,
      changefreq: 'monthly' as const,
      priority: 0.4,
    })),
    ...DEAL_IDS.map((id) => ({ loc: `/rmh-capital/deals/${id}`, changefreq: 'yearly' as const, priority: 0.3 })),
    ...APPLY_TRACKS.map((id) => ({
      loc: `/rmh-capital/careers/apply/${id}`,
      changefreq: 'yearly' as const,
      priority: 0.3,
    })),
    ...INSIGHT_SLUGS.map((id) => ({
      loc: `/rmh-capital/insights/${id}`,
      changefreq: 'yearly' as const,
      priority: 0.3,
    })),
  ];
}
