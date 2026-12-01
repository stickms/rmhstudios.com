/**
 * The reading island's assets, as the router's own head tags (lib/blog/static-article.ts says when it is used).
 *
 * They are ordinary `links` and `scripts` entries of the route's `head()`, so the router gives them the request's CSP nonce
 * like every other tag, and they are marked `data-rmh-island` because the shell otherwise drops every script and
 * modulepreload from a page served without the app (components/SiteHeadContent.tsx, which keeps the ones so marked).
 * The island's stylesheet is not linked: the page already carries the reading and spine styles through its own route.
 */
import { islandEntryAssets } from './document.server';

export const READING_ISLAND_ENTRY = 'components/reading/island.tsx';

export interface ReadingIslandHead {
  links: { rel: 'modulepreload'; href: string; 'data-rmh-island': string }[];
  scripts: { src: string; type: 'module'; 'data-rmh-island': string }[];
}

/** The head entries that load the island, or null when it is not built (the page is then served with the app). */
export function readingIslandHead(): ReadingIslandHead | null {
  const assets = islandEntryAssets(READING_ISLAND_ENTRY);
  if (!assets) return null;
  return {
    links: assets.preloads.map((href) => ({ rel: 'modulepreload' as const, href, 'data-rmh-island': '' })),
    scripts: [{ src: assets.script, type: 'module' as const, 'data-rmh-island': '' }],
  };
}
