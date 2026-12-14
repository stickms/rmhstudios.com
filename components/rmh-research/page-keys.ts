/**
 * RMH Research page keys. The layout writes the key of the page on `.rr[data-rr-page]` and its kind on
 * `.rr[data-rr-kind]`, and the running head marks the section it belongs to. Three pages still wear the old folio
 * sheet (`legacy.css`); the layout wraps those in `.rmhr-root`, the scope that sheet is written for.
 *
 * The kinds are Frege's (FINAL.md section 1): a paper, a researcher and the text being read are objects (a); a
 * search, a field, the register and the library are concepts (F(ξ)), each with its number and its extension; the
 * r-index is a function (f(ξ)). Home is the index of kinds and has none, as do the status, sources, credits and legacy pages.
 */

export type PageKey =
  | 'home'
  | 'search'
  | 'paper'
  | 'authors'
  | 'author'
  | 'fields'
  | 'field'
  | 'topic'
  | 'rindex'
  | 'reader'
  | 'library'
  | 'sources'
  | 'credits'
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
    case '/rmh-research/topics':
      return 'topic';
    case '/rmh-research/r-index':
      return 'rindex';
    case '/rmh-research/read/$paperId':
    case '/rmh-research/read/':
      return 'reader';
    case '/rmh-research/library':
      return 'library';
    case '/rmh-research/sources':
      return 'sources';
    case '/rmh-research/credits':
      return 'credits';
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

/** The kind of thing a page shows. `none` is the index of kinds (home) and every page outside the notation. */
export type PageKind = 'object' | 'concept' | 'function' | 'none';

export const KIND_OF: Readonly<Record<PageKey, PageKind>> = {
  home: 'none',
  search: 'concept',
  paper: 'object',
  authors: 'concept',
  author: 'object',
  fields: 'concept',
  field: 'concept',
  topic: 'concept',
  rindex: 'function',
  reader: 'object',
  library: 'concept',
  sources: 'none',
  credits: 'none',
  psychology: 'none',
  leak: 'none',
  optimization: 'none',
  status: 'none',
  other: 'none',
};

/** The running head's sections, in the order the head names them. */
export type SectionId = 'search' | 'fields' | 'register' | 'rindex' | 'reader' | 'library';

export const SECTIONS: readonly SectionId[] = ['search', 'fields', 'register', 'rindex', 'reader', 'library'];

/** The section each page key lights up in the head. A paper is found through Search; a researcher is in the Register. */
export const SECTION_OF: Readonly<Partial<Record<PageKey, SectionId>>> = {
  search: 'search',
  paper: 'search',
  fields: 'fields',
  field: 'fields',
  topic: 'fields',
  authors: 'register',
  author: 'register',
  rindex: 'rindex',
  reader: 'reader',
  library: 'library',
};
