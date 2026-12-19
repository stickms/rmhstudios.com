/**
 * RMH Research page keys. The layout writes the key of the page on `.rr[data-rr-page]`, and the sheet's head and foot
 * mark the section it belongs to.
 */

export type PageKey =
  | 'home'
  | 'search'
  | 'paper'
  | 'authors'
  | 'author'
  | 'works'
  | 'reports'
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
    case '/rmh-research/authors/$authorId_/works':
    case '/rmh-research/authors/$authorId_.works':
      return 'works';
    case '/rmh-research/reports/':
      return 'reports';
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
  works: 'register',
  reports: 'reports',
  rindex: 'register',
  sources: 'reports',
  psychology: 'reports',
  leak: 'reports',
  optimization: 'reports',
  reader: 'reader',
  library: 'library',
};
