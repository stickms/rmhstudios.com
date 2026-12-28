/** Explore's one list of views (`components/feed/explore-tabs.ts`): what an address names, old names included. */
import { describe, expect, it } from 'vitest';
import { HUB_IDS } from '@/lib/explore-index';
import { SEARCH_TABS } from '@/lib/search/types';
import { VIEW_SEARCH } from '../explore-search';
import { EXPLORE_TAB_IDS, exploreView } from '../explore-tabs';

describe('exploreView', () => {
  it('has a view for every hub, between the overview and the directory', () => {
    expect(EXPLORE_TAB_IDS).toEqual(['top', ...HUB_IDS, 'sections']);
    for (const id of EXPLORE_TAB_IDS) expect(exploreView(id)).toBe(id);
  });

  it('answers a link from when a hub was named by `section`', () => {
    for (const hub of HUB_IDS) expect(exploreView(undefined, hub)).toBe(hub);
    expect(exploreView('top', 'games')).toBe('games');
  });

  it('gives every search tab `/search` can redirect with a view, by its old name too', () => {
    expect(exploreView('blog')).toBe('writing');
    expect(exploreView('builds')).toBe('apps');
    expect(exploreView('places')).toBe('games');
    for (const tab of SEARCH_TABS) if (tab !== 'top') expect(exploreView(tab), tab).not.toBe('top');
  });

  it('is the overview for anything else', () => {
    for (const odd of [undefined, '', 'nope', 'constructor', 3, null]) expect(exploreView(odd, odd)).toBe('top');
  });

  it('searches only corpora the search has', () => {
    for (const tab of Object.values(VIEW_SEARCH)) expect(SEARCH_TABS).toContain(tab);
  });
});
