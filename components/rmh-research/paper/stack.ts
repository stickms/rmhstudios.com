/**
 * Where a sheet sits in its stack, as pure functions (StackNav.tsx reads them against the room's content). The stack
 * is the one the sheet was opened from: the section's list as the wall shows it (the last question's results, a
 * field's papers, a researcher's works), so Next from a search result is the next result. A sheet in no stack (a deep
 * link) has no place and shows no count.
 *
 * The targets are the room's (`SiloTarget`, silo/silo-data.ts) read structurally, so this file does not depend on the
 * scene's data module and survives its changes: a kind it does not know has no address and is skipped.
 */
import { paperLink } from '../paper-link';
import { SECTIONS } from '../page-keys';

export type StackTarget =
  | { kind: 'paper'; workId: string }
  | { kind: 'reader'; workId: string }
  | { kind: 'researcher'; id: string }
  | { kind: 'rindex'; id?: string }
  | { kind: 'field'; slug: string }
  | { kind: 'page'; page: string }
  | { kind: 'search'; q: string }
  | { kind: 'external'; href: string };

export interface StackEntry {
  record: { title: string; kind: string };
  target: StackTarget;
}

/** A sheet of the stack: where it is (route, params, search), the path that names it, and what it is called. */
export interface StackItem {
  path: string;
  to: string;
  params?: Record<string, string>;
  search?: Record<string, string>;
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
  authors: '/rmh-research/authors',
  rindex: '/rmh-research/r-index',
  'rindex-method': '/rmh-research/r-index',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
  topics: '/rmh-research/topics',
  sources: '/rmh-research/sources',
  psychology: '/rmh-research/psychology',
  'feature-leak': '/rmh-research/reports/feature-leak',
  optimization: '/rmh-research/reports/optimization',
};

/** The path and route of a target, or null when it leaves the site or the room does not name it. */
export function itemOf(entry: StackEntry): StackItem | null {
  const { target: t, record } = entry;
  const base = { title: record.title, kind: record.kind };
  switch (t.kind) {
    case 'paper': {
      const link = paperLink(t.workId);
      if (!link || link.kind === 'external') return null;
      return link.to === '/rmh-research/paper/doi/$'
        ? { ...base, path: `/rmh-research/paper/doi/${link.params._splat}`, to: link.to, params: link.params }
        : { ...base, path: `/rmh-research/paper/${link.params.paperId}`, to: link.to, params: link.params };
    }
    case 'reader':
      return { ...base, path: `/rmh-research/read/${t.workId}`, to: '/rmh-research/read/$paperId', params: { paperId: t.workId } };
    case 'researcher':
      return { ...base, path: `/rmh-research/authors/${t.id}`, to: '/rmh-research/authors/$authorId', params: { authorId: t.id } };
    case 'field':
      return { ...base, path: `/rmh-research/fields/${t.slug}`, to: '/rmh-research/fields/$fieldId', params: { fieldId: t.slug } };
    case 'search':
      return { ...base, path: `/rmh-research/search?q=${t.q}`, to: '/rmh-research/search', search: { q: t.q } };
    case 'rindex':
      return { ...base, path: '/rmh-research/r-index', to: '/rmh-research/r-index' };
    case 'page': {
      const path = PAGE_PATH[t.page];
      return path ? { ...base, path, to: path } : null;
    }
    default:
      return null;
  }
}

/** The pages that are a section's own index. */
const DOORS: ReadonlySet<string> = new Set(['search', 'fields', 'register', 'authors', 'reader', 'library']);

const clean = (path: string) => (path.length > 1 ? path.replace(/\/+$/, '') : path);

/** The path of the page being shown, in the form `itemOf` writes it. */
export function herePath(pathname: string, q?: string | null): string {
  let p = pathname;
  try {
    p = decodeURI(pathname);
  } catch {
    // a malformed escape: compare as it came
  }
  p = clean(p);
  return p === '/rmh-research/search' && q ? `${p}?q=${q}` : p;
}

/**
 * The place of `here` in one section's list: its 1-based index, the count, and the neighbours that stay on the site.
 * Null when the list does not hold it.
 */
export function placeIn(list: readonly StackEntry[], here: string): StackPlace | null {
  const items = list.map(itemOf).filter((i): i is StackItem => i !== null);
  const at = items.findIndex((i) => clean(i.path) === here);
  if (at < 0) return null;
  // The stack's own index and the list of results are the places a stack is opened from, not sheets among its sheets.
  const kept = list.filter((e) => itemOf(e) !== null)[at]?.target;
  if (kept && (kept.kind === 'search' || (kept.kind === 'page' && DOORS.has(kept.page)))) return null;
  return { index: at + 1, count: items.length, prev: items[at - 1] ?? null, next: items[at + 1] ?? null };
}

/**
 * The place of `here` among the six stacks. The page's own section is looked at first (a paper hangs in Search), then
 * the others in ring order, so a paper opened from the Library still shows a place when the Search stack lacks it.
 */
export function placeAmong(lists: readonly (readonly StackEntry[])[], here: string, sectionIndex: number | null): StackPlace | null {
  const order = SECTIONS.map((_, i) => i).sort((a, b) => Number(b === sectionIndex) - Number(a === sectionIndex) || a - b);
  for (const i of order) {
    const place = placeIn(lists[i] ?? [], here);
    if (place) return place;
  }
  return null;
}
