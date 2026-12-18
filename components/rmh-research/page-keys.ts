/**
 * RMH Research page keys. The layout writes the key of the page on `.rr[data-rr-page]`, and the sheet's head and foot
 * mark the section it belongs to. Three pages still wear the old folio sheet (`legacy.css`) until the reports are
 * rebuilt on the paper; the layout wraps those in `.rmhr-root`, the scope that sheet is written for.
 *
 * `KIND_OF` and `LEGACY_KEYS` are read only by the pages not yet set on the paper (`data-rr-kind` is a hook of their
 * old stylesheets). Nothing new reads them.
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
  psychology: 'none',
  leak: 'none',
  optimization: 'none',
  status: 'none',
  other: 'none',
};

/**
 * The six stacks, in ring order: the head and foot name them, the room hangs them, and the home document lists them.
 * `reports` was `rindex`: the r-index is a method sheet in the Researchers stack now.
 */
export type SectionId = 'search' | 'fields' | 'register' | 'reports' | 'reader' | 'library';

export const SECTIONS: readonly SectionId[] = ['search', 'fields', 'register', 'reports', 'reader', 'library'];

/** The section each page key falls in. A paper is found through Search; a researcher and the r-index are in Researchers. */
export const SECTION_OF: Readonly<Partial<Record<PageKey, SectionId>>> = {
  search: 'search',
  paper: 'search',
  fields: 'fields',
  field: 'fields',
  topic: 'fields',
  authors: 'register',
  author: 'register',
  rindex: 'register',
  sources: 'reports',
  psychology: 'reports',
  leak: 'reports',
  optimization: 'reports',
  reader: 'reader',
  library: 'library',
};
