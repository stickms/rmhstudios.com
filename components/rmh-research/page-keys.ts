/**
 * RMH Research page keys. The layout writes the key of the page on `.rr[data-rr-page]`, and the bar marks the
 * section it belongs to. Three pages still wear the old folio sheet (`legacy.css`); the layout wraps those in
 * `.rmhr-root`, the scope that sheet is written for.
 */

export type PageKey =
  | 'home'
  | 'search'
  | 'paper'
  | 'authors'
  | 'author'
  | 'fields'
  | 'field'
  | 'rindex'
  | 'reader'
  | 'library'
  | 'sources'
  | 'psychology'
  | 'leak'
  | 'optimization'
  | 'status'
  | 'other';

/** The key of the page a router leaf renders. */
export function pageKeyFor(routeId: string | undefined): PageKey {
  switch (routeId) {
    case '/rmh-research/':
      return 'home';
    case '/rmh-research/search':
      return 'search';
    case '/rmh-research/paper/$paperId':
    case '/rmh-research/paper/doi/$':
      return 'paper';
    case '/rmh-research/authors/':
      return 'authors';
    case '/rmh-research/authors/$authorId':
      return 'author';
    case '/rmh-research/fields/':
      return 'fields';
    case '/rmh-research/fields/$fieldId':
      return 'field';
    case '/rmh-research/r-index':
      return 'rindex';
    case '/rmh-research/read/$paperId':
    case '/rmh-research/read/':
      return 'reader';
    case '/rmh-research/library':
      return 'library';
    case '/rmh-research/sources':
      return 'sources';
    case '/rmh-research/psychology':
      return 'psychology';
    case '/rmh-research/reports/feature-leak':
      return 'leak';
    case '/rmh-research/reports/optimization':
      return 'optimization';
    default:
      return 'other';
  }
}

/** Pages drawn on the old folio sheet, wrapped in `.rmhr-root` by the layout. */
export const LEGACY_KEYS: ReadonlySet<PageKey> = new Set(['psychology', 'leak', 'optimization']);

/** The bar's sections, and the page keys each one lights up for. */
export const SECTION_OF: Readonly<Partial<Record<PageKey, 'search' | 'fields' | 'authors' | 'rindex' | 'library'>>> = {
  search: 'search',
  paper: 'search',
  fields: 'fields',
  field: 'fields',
  authors: 'authors',
  author: 'authors',
  rindex: 'rindex',
  library: 'library',
  reader: 'library',
};
