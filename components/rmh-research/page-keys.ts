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

/**
 * Each page's tint chip and two-letter code for the menu (the site scheme: a page's one tint, never a ground), and the
 * ground the Colophon table lists. Chunk-1 pages are all vellum; the tints follow section 2.9 of the scheme.
 */
export const PAGE_SWATCH: Readonly<Record<'index' | 'archive' | 'authors' | 'fields' | 'rindex' | 'cabinet' | 'academy' | 'methods' | 'colophon' | 'psychology', { ground: string; tint: string; code: string }>> = {
  index: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'IX' },
  archive: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'AR' },
  fields: { ground: '#f3ebdb', tint: '#2c4a7a', code: 'FI' },
  authors: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'AU' },
  rindex: { ground: '#17497f', tint: '#2c4a7a', code: 'RX' },
  cabinet: { ground: '#f3ebdb', tint: '#6f4a2a', code: 'CA' },
  academy: { ground: '#4a1420', tint: '#7d2f4a', code: 'AC' },
  methods: { ground: '#d6c398', tint: '#8a1c1c', code: 'ME' },
  colophon: { ground: '#ffffff', tint: '#1d1712', code: 'CO' },
  psychology: { ground: '#e9e9e4', tint: '#8c4810', code: 'PS' },
};
