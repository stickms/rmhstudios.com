import type { SearchTab } from '@/lib/search/types';
import type { ExploreTabId } from './explore-tabs';

/**
 * What typing in a view searches. A view with no corpus of its own (communities, tags, the directory) is left out: a
 * query there is answered from the whole site, on the overview.
 */
export const VIEW_SEARCH: Readonly<Partial<Record<ExploreTabId, SearchTab>>> = {
  top: 'top',
  games: 'games',
  apps: 'apps',
  people: 'people',
  library: 'library',
  writing: 'blog',
  posts: 'posts',
};
