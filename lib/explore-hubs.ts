/**
 * The hubs of Explore, in order. Alone in its file because the route's `validateSearch` needs the names, and what a route
 * imports is in the entry every page loads: from lib/explore-index the whole of the map's layout came with them.
 */
export const HUB_IDS = ['games', 'apps', 'people', 'communities', 'tags', 'library', 'writing', 'posts'] as const;
export type HubId = (typeof HUB_IDS)[number];
