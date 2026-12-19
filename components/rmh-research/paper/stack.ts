/**
 * Where a sheet sits among its neighbours, as pure functions (StackNav.tsx reads them against the place the sheet was
 * opened from). The stack is the leaves of that place as the wall hangs them, in the order they hang (the papers of a
 * result page, a field, a researcher's papers, the library), so Next from a result is the next result and the count is
 * the place's own. Places on the wall, sorts and filters are not sheets among sheets and are left out. A sheet opened
 * by its address, with no place behind it, has no stack and shows no count.
 *
 * The targets are the room's (`SiloTarget`, silo/silo-data.ts) read structurally, so this file does not depend on the
 * scene's data module: a kind it does not know has no address and is skipped.
 */
import { paperLink } from '../paper-link';

export type StackTarget =
  | { kind: 'paper'; workId: string }
  | { kind: 'reader'; workId: string }
  | { kind: 'researcher'; id: string }
  | { kind: 'field'; slug: string }
  | { kind: 'page'; page: string }
  | { kind: 'search'; q: string }
  | { kind: 'href'; href: string }
  | { kind: 'external'; href: string }
  | { kind: 'retry' };

/** A sheet of a place, read as far as the stack needs: the face, where it leads and what it is on the wall. */
export interface StackEntry {
  record: { title: string; kind: string };
  target: StackTarget;
  role?: 'leaf' | 'place' | 'choice';
}

/** A sheet of the stack: where it leads (`href`, as the router writes it), the path that names it, and what it is called. */
export interface StackItem {
  href: string;
  path: string;
  title: string;
  kind: string;
}

export interface StackPlace {
  /** 1-based. */
  index: number;
  count: number;
  prev: StackItem | null;
  next: StackItem | null;
}

const PAGE_PATH: Record<string, string> = {
  search: '/rmh-research/search',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  rindex: '/rmh-research/r-index',
  'rindex-method': '/rmh-research/r-index',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
  topics: '/rmh-research/topics',
  sources: '/rmh-research/sources',
  psychology: '/rmh-research/psychology',
  reports: '/rmh-research/reports',
  'feature-leak': '/rmh-research/reports/feature-leak',
  optimization: '/rmh-research/reports/optimization',
};

const clean = (path: string) => (path.length > 1 ? path.replace(/\/+$/, '') : path);

/** The address a target leads to on the site, or null when it leaves the site or the room does not name it. */
export function hrefOf(target: StackTarget): string | null {
  switch (target.kind) {
    case 'paper': {
      const link = paperLink(target.workId);
      if (!link || link.kind === 'external') return null;
      return link.to === '/rmh-research/paper/doi/$' ? `/rmh-research/paper/doi/${link.params._splat}` : `/rmh-research/paper/${link.params.paperId}`;
    }
    case 'reader':
      return `/rmh-research/read/${target.workId}`;
    case 'researcher':
      return `/rmh-research/authors/${target.id}`;
    case 'field':
      return `/rmh-research/fields/${target.slug}`;
    case 'search':
      return `/rmh-research/search?q=${encodeURIComponent(target.q)}`;
    case 'page':
      return PAGE_PATH[target.page] ?? null;
    case 'href':
      return target.href.startsWith('/rmh-research') ? target.href : null;
    default:
      return null;
  }
}

/** The sheet as a stack item, or null when it leads off the site. */
export function itemOf(entry: StackEntry): StackItem | null {
  const href = hrefOf(entry.target);
  return href ? { href, path: clean(href.split(/[?#]/)[0] ?? href), title: entry.record.title, kind: entry.record.kind } : null;
}

/** The address of the page being shown, as `itemOf` writes it: the path alone, and the path with its search. */
export interface HerePath {
  path: string;
  full: string;
}

export function herePath(pathname: string, searchStr = ''): HerePath {
  let p = pathname;
  try {
    p = decodeURI(pathname);
  } catch {
    // a malformed escape: compare as it came
  }
  p = clean(p);
  return { path: p, full: `${p}${searchStr}` };
}

/**
 * The place of `here` among a place's sheets: its 1-based index, the count and the neighbours that stay on the site. Only
 * leaves count (a choice or a place is not a sheet among sheets), and a sheet that leads off the site is skipped. A
 * sheet whose address carries a search (`?view=map`) is matched by the whole address, any other by its path. Null when
 * the place does not hold it.
 */
export function stackOf(sheets: readonly StackEntry[], here: HerePath): StackPlace | null {
  const items = sheets.filter((s) => (s.role ?? 'leaf') === 'leaf').map(itemOf).filter((i): i is StackItem => i !== null);
  const at = items.findIndex((i) => (i.href.includes('?') ? clean(i.href) === here.full : i.path === here.path));
  if (at < 0) return null;
  return { index: at + 1, count: items.length, prev: items[at - 1] ?? null, next: items[at + 1] ?? null };
}
