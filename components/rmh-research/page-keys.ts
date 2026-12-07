/**
 * RMH Research page identities. Each page is its own room: the layout writes
 * the page's key on `.rmhr-root[data-rmhr-page]`, the page's own sheet defines
 * its palette as one scoped variable group under that key, and the bar's lower
 * rule and the menu's swatches read from here. The chrome (bar, footer, menu)
 * keeps fixed colours; the only coupling is the rule under the bar.
 *
 * Pages that have not been redesigned yet resolve to `legacy` and keep the
 * foundation sheet's vellum and walnut.
 */

export type PageKey =
  | 'index'
  | 'archive'
  | 'paper'
  | 'authors'
  | 'author'
  | 'fields'
  | 'field'
  | 'cabinet'
  | 'plate'
  | 'rindex'
  | 'academy'
  | 'methods'
  | 'colophon'
  | 'psychology'
  | 'status'
  | 'legacy';

/** The key of the page a router leaf renders. `section` is the `$section` param of the shared section route. */
export function pageKeyFor(routeId: string | undefined, section?: string): PageKey {
  switch (routeId) {
    case '/rmh-research/':
      return 'index';
    case '/rmh-research/archive':
      return 'archive';
    case '/rmh-research/paper/$paperId':
      return 'paper';
    case '/rmh-research/authors/':
      return 'authors';
    case '/rmh-research/authors/$authorId':
      return 'author';
    case '/rmh-research/fields/':
      return 'fields';
    case '/rmh-research/fields/$fieldId':
      return 'field';
    case '/rmh-research/cabinet/$fieldId':
      return 'plate';
    case '/rmh-research/r-index':
      return 'rindex';
    case '/rmh-research/psychology':
      return 'psychology';
    case '/rmh-research/$section':
      return section === 'academy' || section === 'methods' || section === 'cabinet' || section === 'colophon' ? section : 'status';
    default:
      return 'legacy';
  }
}

/** The colour of each page's ground, and its two-letter code, for the menu's contact sheet of the site. */
export const PAGE_SWATCH: Readonly<Record<'index' | 'archive' | 'authors' | 'fields' | 'rindex' | 'cabinet' | 'academy' | 'methods' | 'colophon' | 'psychology', { ground: string; code: string }>> = {
  index: { ground: '#120d1c', code: 'IX' },
  archive: { ground: '#e6eadf', code: 'AR' },
  fields: { ground: '#d9d2ec', code: 'FI' },
  authors: { ground: '#f4d21f', code: 'AU' },
  rindex: { ground: '#17497f', code: 'RX' },
  cabinet: { ground: '#20140d', code: 'CA' },
  academy: { ground: '#4a1420', code: 'AC' },
  methods: { ground: '#d6c398', code: 'ME' },
  colophon: { ground: '#ffffff', code: 'CO' },
  psychology: { ground: '#e9e9e4', code: 'PS' },
};

/** The rule under the bar for a page: its accent, set by the page's own sheet through `--pg-rule`. */
export const DEFAULT_RULE = '#8a1c1c';
