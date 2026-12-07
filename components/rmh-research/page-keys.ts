/**
 * RMH Research page keys. The layout writes the key of the page on `.rmhr-root[data-rmhr-page]`; the page's sheet
 * may read it for layout, but every page shares the folio's grounds, faces and chrome (site scheme). The menu's
 * tint chips and the Colophon's table of leaves read from `PAGE_SWATCH`. `legacy` is any route with no key.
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
  | 'leak'
  | 'optimization'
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
    case '/rmh-research/reports/feature-leak':
      return 'leak';
    case '/rmh-research/reports/optimization':
      return 'optimization';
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
export const PAGE_SWATCH: Readonly<Record<'index' | 'archive' | 'authors' | 'fields' | 'rindex' | 'cabinet' | 'academy' | 'methods' | 'colophon' | 'psychology' | 'leak' | 'optimization', { ground: string; tint: string; code: string }>> = {
  index: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'IX' },
  archive: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'AR' },
  fields: { ground: '#f3ebdb', tint: '#2c4a7a', code: 'FI' },
  authors: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'AU' },
  rindex: { ground: '#f3ebdb', tint: '#2c4a7a', code: 'RX' },
  cabinet: { ground: '#f3ebdb', tint: '#6f4a2a', code: 'CA' },
  academy: { ground: '#f3ebdb', tint: '#7d2f4a', code: 'AC' },
  methods: { ground: '#f3ebdb', tint: '#8a1c1c', code: 'ME' },
  colophon: { ground: '#f3ebdb', tint: '#1d1712', code: 'CO' },
  psychology: { ground: '#f3ebdb', tint: '#8f4a10', code: 'PS' },
  leak: { ground: '#f3ebdb', tint: '#a3301f', code: 'FL' },
  optimization: { ground: '#f3ebdb', tint: '#33407e', code: 'OP' },
};
