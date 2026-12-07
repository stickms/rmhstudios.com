/**
 * Rebar & Rutabaga: the site's pages. The menu overlay draws each page's figure glyph from this (a disc for the
 * menu, a docket for the kitchen, a bottle for the cellar...), in ink on plate. The room does not change from page to
 * page, so the pearl wipe is always steel and no page carries a ground of its own.
 */
export type PageKey =
  'index' | 'menu' | 'kitchen' | 'cellar' | 'house' | 'rooms' | 'private-dining' | 'reservations' | 'visit';

/** The figure each page is drawn from, as a glyph in the menu overlay. */
export type PageGlyph = 'candle' | 'disc' | 'docket' | 'bottle' | 'hook' | 'plan' | 'setting' | 'tally' | 'arrow';

export interface PageEntry {
  key: PageKey;
  path: string;
  glyph: PageGlyph;
}

export const PAGE_GROUNDS: readonly PageEntry[] = [
  { key: 'index', path: '/rebar-rutabaga', glyph: 'candle' },
  { key: 'menu', path: '/rebar-rutabaga/menu', glyph: 'disc' },
  { key: 'kitchen', path: '/rebar-rutabaga/kitchen', glyph: 'docket' },
  { key: 'cellar', path: '/rebar-rutabaga/cellar', glyph: 'bottle' },
  { key: 'house', path: '/rebar-rutabaga/house', glyph: 'hook' },
  { key: 'rooms', path: '/rebar-rutabaga/rooms', glyph: 'plan' },
  { key: 'private-dining', path: '/rebar-rutabaga/private-dining', glyph: 'setting' },
  { key: 'reservations', path: '/rebar-rutabaga/reservations', glyph: 'tally' },
  { key: 'visit', path: '/rebar-rutabaga/visit', glyph: 'arrow' },
];

/** Tempered steel: the ground of every page, the bar, the overlay, the footer and the pearl wipe. */
export const STEEL = '#161220';
