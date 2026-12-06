/**
 * The sitemap entries for RMH Cars' parameterised pages: the seven model pages
 * (`/rmh-cars/models/$model`) and the five editorial pages (`/rmh-cars/$page`).
 * Read by the `pages` section in `lib/sitemap.server.ts`, like RMH PMC's
 * umbrellas: the lists are checked-in (`MODEL_SLUGS`, `PAGE_SLUGS`), not the
 * database. The index and the showroom come from `lib/verticals.ts`.
 */
import { MODEL_SLUGS, PAGE_SLUGS } from './site';

export interface CarsSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function carsSitemapRoutes(): CarsSitemapEntry[] {
  return [
    ...PAGE_SLUGS.map((slug) => ({ loc: `/rmh-cars/${slug}`, changefreq: 'monthly' as const, priority: 0.4 })),
    ...MODEL_SLUGS.map((slug) => ({ loc: `/rmh-cars/models/${slug}`, changefreq: 'monthly' as const, priority: 0.4 })),
  ];
}
