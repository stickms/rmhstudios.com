import { HUB_IDS, type HubId } from '@/lib/explore-hubs';

/**
 * EXPLORE'S VIEWS, one list (owner, 2026-12-27: "the tabs at the top and on the left sidebar are desynced/point at
 * different things"). The overview, a view for each hub on the map, and Everything, the directory. The strip over the
 * page, the index under "Explore" in the sidebar, the map's hubs and every "See all" name a view from it, and the view
 * on screen is the address's `?tab=` and nothing else.
 *
 * The route module imports this, so it is in the entry every page loads: only what an address needs belongs here.
 */
export const OVERVIEW = 'top' as const;
/** A page of links and not a corpus (owner, 2026-12-02; named "Everything" 2026-12-15). */
export const SECTIONS_TAB = 'sections' as const;

export type ExploreTabId = typeof OVERVIEW | HubId | typeof SECTIONS_TAB;

/** Every view, in the order the strip and the sidebar draw them. */
export const EXPLORE_TAB_IDS: readonly ExploreTabId[] = [OVERVIEW, ...HUB_IDS, SECTIONS_TAB];

/** The names these views had in links made before 2026-12-27, and the search tabs `/search` still redirects with. */
const FORMER: Readonly<Record<string, ExploreTabId>> = { places: 'games', builds: 'apps', blog: 'writing' };

const isView = (value: unknown): value is ExploreTabId => (EXPLORE_TAB_IDS as readonly unknown[]).includes(value);

/** The view an address names. `section` is where a hub's view was named before the two lists became one. */
export function exploreView(tab: unknown, section?: unknown): ExploreTabId {
  if (isView(section)) return section;
  if (isView(tab)) return tab;
  return (typeof tab === 'string' && Object.hasOwn(FORMER, tab) && FORMER[tab]) || OVERVIEW;
}
