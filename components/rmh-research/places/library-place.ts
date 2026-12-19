/**
 * The place at /rmh-research/library, as data: the papers the reader keeps, each a leaf, with how far along they are
 * and their tags as the sheets that sort them. Pure: the page hands in the papers (the account's, or the ones kept in
 * this browser), the query in force and the words.
 *
 * The order is the order the sheets hang in (`placeSlot`). The three "how far along" sheets come first, as choices:
 * the one in force carries the ruled box and a click on it clears it. Then the tags, each a place of its own (the
 * library narrowed to that tag, at most six), then the pages the library opens (connections, the map, export and
 * watches; leaves, as the `?view=` address says), then the papers. A tag place has the statuses and the papers only.
 * The find box and the order are not on the wall; the document keeps them (the address does hold `q` and `sort`).
 * A library with nothing in it, or nothing that matches, is one sheet with the sentence the page always had, and
 * one that did not load asks again. A library longer than a page of the wall (`LIBRARY_PAGE` papers) goes on in the
 * next place (`?page=2`), reached by scrolling past the last row, as the pages of a search are; the tags and the pages
 * the library opens hang on the first page only, and the three choices on every page.
 */
import { placeIdOf, rankOf } from '../silo/place';
import type { Place, PlaceSheet } from '../silo/silo-types';

export const LIBRARY = '/rmh-research/library';
export const LIBRARY_TAGS_MAX = 6;
/** The papers one place of the library hangs. With the choices, six tags and three pages it stays within a place. */
export const LIBRARY_PAGE = 30;
export const LIBRARY_STATUSES = ['to_read', 'reading', 'done'] as const;
export type LibraryStatus = (typeof LIBRARY_STATUSES)[number];
export type LibraryViewName = 'connections' | 'map' | 'export';

/** What the address says about the list: the words, how far along, the tag and the order. */
export interface LibraryQuery {
  q?: string | undefined;
  sort?: 'added' | 'updated' | 'year' | 'title' | undefined;
  status?: LibraryStatus | undefined;
  tag?: string | undefined;
  /** 2 and up; absent is the first page. */
  page?: number | undefined;
}

/** One kept paper as a sheet shows it, wherever it is kept. */
export interface LibraryItem {
  id: string;
  title: string;
  byline: string;
  status: LibraryStatus;
  tags: readonly string[];
  /** A notice on the paper (a retraction, a correction), in words: it is part of the sheet's kind line. */
  flag?: string | undefined;
}

export type LibraryLoad =
  | { status: 'loading' }
  | { status: 'failed' }
  | {
      status: 'ready';
      /** The papers that match, in order; the place hangs as many as the wall holds. */
      items: readonly LibraryItem[];
      /** How many match, across every page. */
      total: number;
      /** More than `items` hold are still to be fetched (the account's list is read a page at a time). */
      more?: boolean;
      /** The tags in use, most used first. */
      tags: readonly { tag: string; count: number }[];
    };

export interface LibraryPlaceWords {
  /** "Your library". */
  title: string;
  lobby: string;
  /** "Free to read": the place before it in the ring. */
  reader: string;
  /** The kind line of a status sheet ("How far along") and of a tag sheet ("Your tags"). */
  statusKind: string;
  tagKind: string;
  /** The kind line of the pages the library opens. */
  page: string;
  untitled: string;
  status(status: LibraryStatus): string;
  /** "12 kept". */
  kept(count: number): string;
  /** "12 kept in this browser". */
  keptHere(count: number): string;
  /** "Papers 31 to 60": the neighbouring page of the library. */
  range(from: number, to: number): string;
  view: Record<LibraryViewName, string>;
  none: string;
  empty: string;
  failed: string;
}

/** The address of the library for a query, canonical (`placeIdOf`): what a choice or a tag sheet navigates to. */
export function libraryHref(query: LibraryQuery): string {
  return placeIdOf(LIBRARY, { ...query }) ?? LIBRARY;
}

export const viewHref = (view: LibraryViewName): string => `${LIBRARY}?view=${view}`;

export const filtered = (query: LibraryQuery): boolean => !!(query.q || query.tag || query.status);

/**
 * The library place. `here` is true for the papers kept in this browser (no account): they have no connections, map
 * or watches, so only the export page hangs.
 */
export function libraryPlace(query: LibraryQuery, here: boolean, load: LibraryLoad, words: LibraryPlaceWords): Place {
  const id = libraryHref(query);
  const page = query.page ?? 1;
  const head = libraryHref({ ...query, page: undefined });
  const tagged = !!query.tag;
  const title = tagged ? (query.tag ?? words.title) : words.title;
  const back = [
    ...(page > 1 ? [{ href: head, title }] : []),
    ...(head !== LIBRARY ? [{ href: LIBRARY, title: words.title }] : []),
    { href: '/rmh-research', title: words.lobby },
  ];
  const base = {
    id,
    title,
    back,
    ...(page === 1 && !tagged ? { prev: { href: '/rmh-research/read', title: words.reader } } : {}),
    rank: rankOf(id),
  };
  const one = (suffix: string, title: string): PlaceSheet[] => [
    { role: 'leaf', target: { kind: 'retry' }, record: { id: `library:${suffix}`, kind: '', title, meta: '', open: 'go' } },
  ];
  if (load.status === 'loading') return { ...base, line: '', sheets: [], state: 'loading' };
  if (load.status === 'failed') return { ...base, line: '', sheets: one('failed', words.failed), state: 'failed' };

  const line = here ? words.keptHere(load.total) : words.kept(load.total);
  if (load.items.length === 0) {
    return { ...base, line: '', sheets: one('none', filtered(query) ? words.none : words.empty), state: 'empty' };
  }

  const statuses: PlaceSheet[] = LIBRARY_STATUSES.map((st) => {
    const current = query.status === st;
    return {
      role: 'choice',
      current,
      target: { kind: 'href', href: libraryHref({ ...query, status: current ? undefined : st }) },
      record: { id: `library:status:${st}`, kind: words.statusKind, title: words.status(st), meta: '', open: 'go' },
    };
  });
  const tags: PlaceSheet[] = tagged
    ? []
    : load.tags.slice(0, LIBRARY_TAGS_MAX).map(
        ({ tag, count }): PlaceSheet => ({
          role: 'place',
          target: { kind: 'href', href: libraryHref({ sort: query.sort, tag }) },
          record: { id: `library:tag:${tag}`, kind: words.tagKind, title: tag, meta: words.kept(count), open: 'go' },
        }),
      );
  const views: PlaceSheet[] = tagged
    ? []
    : (here ? (['export'] as const) : (['connections', 'map', 'export'] as const)).map(
        (view): PlaceSheet => ({
          role: 'leaf',
          target: { kind: 'href', href: viewHref(view) },
          record: { id: `library:view:${view}`, kind: words.page, title: words.view[view], meta: '', open: 'go' },
        }),
      );
  const fixed = page > 1 ? statuses : [...statuses, ...tags, ...views];
  const seen = new Set<string>();
  const papers: PlaceSheet[] = [];
  for (const item of load.items) {
    if (seen.has(item.id)) continue;
    seen.add(item.id);
    papers.push({
      role: 'leaf',
      target: { kind: 'paper', workId: item.id },
      record: {
        id: `library:paper:${item.id}`,
        kind: [words.status(item.status), item.flag].filter(Boolean).join(' · '),
        title: item.title.trim() || words.untitled,
        meta: item.byline,
        ...(item.tags.length ? { note: item.tags.join(', ') } : {}),
        open: 'go',
      },
    });
  }
  const from = (page - 1) * LIBRARY_PAGE;
  const hung = papers.slice(from, from + LIBRARY_PAGE);
  if (hung.length === 0) return { ...base, line, sheets: [...statuses, ...one('none', words.none)], state: 'empty' };
  const nextFrom = from + LIBRARY_PAGE;
  const more = papers.length > nextFrom || !!load.more;
  const last = Math.min(load.total, nextFrom + LIBRARY_PAGE);
  const near = (n: number) => ({ href: libraryHref({ ...query, page: n > 1 ? n : undefined }), title: words.range((n - 1) * LIBRARY_PAGE + 1, Math.min(load.total, n * LIBRARY_PAGE)) });
  return {
    ...base,
    ...(page > 1 ? { prev: near(page - 1) } : {}),
    ...(more && last > nextFrom ? { next: near(page + 1) } : {}),
    line,
    sheets: [...fixed, ...hung],
    state: 'ready',
  };
}
