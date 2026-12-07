/**
 * The sitemap entries for RMH Deeplink's pages under `/deeplink/$page`, `/deeplink/capabilities/$id` and
 * `/deeplink/atlas/$region`. Read by the `pages` section in `lib/sitemap.server.ts`, like RMH PMC's umbrellas: the
 * lists are checked in (`lib/deeplink/site.ts`), not the database. The front page comes from `lib/verticals.ts`.
 */
import { CAPABILITY_IDS, DEEPLINK_PAGES, DEEPLINK_ROUTED_PAGES, REGION_IDS } from './site';

const ROUTED: readonly string[] = DEEPLINK_ROUTED_PAGES;

export interface DeeplinkSitemapEntry {
  loc: string;
  changefreq: 'monthly';
  priority: number;
}

export function deeplinkSitemapRoutes(): DeeplinkSitemapEntry[] {
  return [
    ...DEEPLINK_PAGES.filter((p) => !ROUTED.includes(p)).map((p) => ({ loc: `/deeplink/${p}`, changefreq: 'monthly' as const, priority: 0.5 })),
    ...CAPABILITY_IDS.map((id) => ({ loc: `/deeplink/capabilities/${id}`, changefreq: 'monthly' as const, priority: 0.4 })),
    ...REGION_IDS.map((id) => ({ loc: `/deeplink/atlas/${id}`, changefreq: 'monthly' as const, priority: 0.4 })),
  ];
}
