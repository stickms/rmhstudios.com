/**
 * The sitemap entries for RMH Fashion's collection pages
 * (`/rmh-fashion/collections/$id`). Read by the `pages` section in
 * `lib/sitemap.server.ts`: the list is checked-in data (`COLLECTION_IDS`), not
 * the database. The microsite's fixed pages come from `lib/verticals.ts`.
 */
import { COLLECTION_IDS } from './collection-ids';

export interface FashionSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function fashionSitemapRoutes(): FashionSitemapEntry[] {
  return COLLECTION_IDS.map((id) => ({ loc: `/rmh-fashion/collections/${id}`, changefreq: 'monthly', priority: 0.4 }));
}
