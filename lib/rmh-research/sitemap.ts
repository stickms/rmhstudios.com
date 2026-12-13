/**
 * The sitemap entries of RMH Research beyond its fixed pages (`lib/verticals.ts`): one page per OpenAlex field.
 * Papers and researchers are live lookups across the whole index, so they are not listed. Read by the `pages`
 * section in `lib/sitemap.server.ts`.
 */
import { FIELDS } from './scholar/fields';

export interface ResearchSitemapEntry {
  loc: string;
  changefreq: 'weekly' | 'monthly';
  priority: number;
}

export function researchSitemapRoutes(): ResearchSitemapEntry[] {
  return FIELDS.map((f) => ({ loc: `/rmh-research/fields/${f.slug}`, changefreq: 'weekly' as const, priority: 0.5 }));
}
