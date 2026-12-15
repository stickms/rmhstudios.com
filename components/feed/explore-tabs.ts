import { SEARCH_TABS, type SearchTab } from '@/lib/search/types';

/**
 * Explore's tabs: the search corpora plus "Everything" at the end (owner, 2026-12-02: the link left the sidebar for a
 * tab; named "Everything", once "All sections", 2026-12-15). `sections` is a page of links, not a corpus, so it lives here rather than in `SEARCH_TAB_KINDS`, which the
 * search API and its result renderer share; nothing there changes.
 */
export const SECTIONS_TAB = 'sections' as const;

export type ExploreTabId = SearchTab | typeof SECTIONS_TAB;

/** Every tab in display order: the search tabs, then All sections. */
export const EXPLORE_TAB_IDS: readonly ExploreTabId[] = [...SEARCH_TABS, SECTIONS_TAB];

export function isExploreTab(value: unknown): value is ExploreTabId {
  return typeof value === 'string' && (EXPLORE_TAB_IDS as readonly string[]).includes(value);
}
