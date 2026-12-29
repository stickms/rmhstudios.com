/** Contracts for the Explore payload, tips leaderboard and the people typeahead (redesign audit C1). Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { ExploreResult } from '@/lib/explore.server';
import type { ExploreIndexModel } from '@/lib/explore-index';
import type { ExploreShelves } from '@/lib/explore-index.server';
import type { ResolvedUser } from '@/lib/user-display';

export const exploreApi = endpoint<{
  res: ExploreResult;
}>()({
  method: 'GET',
  path: '/api/explore',
});

/**
 * Explore's index (the landing view's map of the site, laid out by `buildExploreIndex`) for the `~` modal over any page
 * (`components/explore/ExploreModal.tsx`). Fetched when the modal opens, never on a page load. Per viewer, like
 * `/api/explore`: the people and posts in it leave out whom the viewer has hidden.
 */
export const exploreMapApi = endpoint<{
  res: {
    index: ExploreIndexModel;
    /** What a hub's view lists beyond the index: the builds, and the writing with its dates. */
    sidebar: ExploreShelves;
  };
}>()({
  method: 'GET',
  path: '/api/explore/map',
});

export const tipsLeaderboardApi = endpoint<{
  query: {
    range?: 'week' | 'all';
  };
  res: {
    range: 'week' | 'all';
    leaders: {
      user: ResolvedUser;
      total: number;
    }[];
  };
}>()({
  method: 'GET',
  path: '/api/tips/leaderboard',
});

export const searchUsersApi = endpoint<{
  query: {
    q: string;
  };
  res: {
    users: ResolvedUser[];
  };
}>()({
  method: 'GET',
  path: '/api/users/search',
});
