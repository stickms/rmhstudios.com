/**
 * Contracts of the reader's saved library of papers. Client-safe: types and a few constants only. The schemas are in
 * `library/schemas.ts`, the database work in `library/library.server.ts`, the handlers in
 * `api/research.library*.server.ts`. Every route needs a signed-in member and answers `Cache-Control: private,
 * no-store`, because each body is one member's own list.
 *
 * A saved paper is addressed by the site's paper address, the `id` of the `Work` the page shows (`W…`, or `pmid:…` for
 * a paper only PubMed knows), never by a DOI: saving resolves any address to that one, so read and change it by
 * `work.id`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { CiteRecord } from './cite-record';
import type {
  libraryExportQuery,
  libraryItemQuery,
  libraryListQuery,
  librarySaveBody,
  libraryUpdateBody,
} from './library/schemas';

/** Where the member is with a paper. The same values as the `ResearchReadStatus` enum in the schema. */
export const READ_STATUSES = ['to_read', 'reading', 'done'] as const;
export type ReadStatus = (typeof READ_STATUSES)[number];

/**
 * `added` and `updated` are newest first, `year` newest first with undated papers last, `title` A to Z. The list
 * defaults to `updated`, the order the library's index keeps.
 */
export const LIBRARY_SORTS = ['added', 'updated', 'year', 'title'] as const;
export type LibrarySort = (typeof LIBRARY_SORTS)[number];

/** The limits the server holds the library to, so a form can say them before it is refused. */
export const LIBRARY_LIMITS = {
  /** Papers one member may keep. Saving past it is refused with `QUOTA_EXCEEDED`. */
  papers: 5000,
  /** Tags on one paper, and the length of each after trimming. */
  tags: 20,
  tagLength: 40,
  note: 4000,
  lastPage: 100_000,
  /** Rows per list page: the default and the most a page may ask for. */
  pageSize: 30,
  pageSizeMax: 50,
  /** Papers an export may name with `ids`. */
  exportIds: 500,
  /** Tags the list answer counts, most used first. */
  topTags: 50,
} as const;

/** One saved paper as the library page shows it. Dates are ISO strings. */
export interface SavedWorkView {
  workId: string;
  title: string;
  /** The byline, cut short: `J. Doudna, E. Charpentier et al.`. */
  authors: string;
  year: number | null;
  venue: string | null;
  doi: string | null;
  fieldId: number | null;
  tags: string[];
  note: string;
  status: ReadStatus;
  lastPage: number | null;
  /** The member's highlights and notes on this paper, which removing it removes too. */
  highlights: number;
  createdAt: string;
  updatedAt: string;
  /** The snapshot taken when the paper was saved, for copying a reference without asking the sources. */
  citation: CiteRecord;
}

export interface LibraryTagCount {
  tag: string;
  count: number;
}

export interface LibraryListResponse {
  items: SavedWorkView[];
  /** Pass back as `cursor` for the next page; null on the last page. Only valid with the same `sort`. */
  nextCursor: string | null;
  /** Papers matching the filters, across every page. */
  total: number;
  /** The most used tags across the whole library (not only the filtered rows), most used first. */
  tags: LibraryTagCount[];
}

/** The member's library, filtered, sorted and paged. 400 for a cursor that does not belong to the sort. */
export const libraryListApi = endpoint<{
  query: z.infer<typeof libraryListQuery>;
  res: LibraryListResponse;
}>()({ method: 'GET', path: '/api/research/library' });

/**
 * Save a paper by any address. The server reads the paper from the sources itself and keeps a snapshot; saving it
 * again refreshes the snapshot and keeps the member's tags, note, status and place. 404 when no index knows the id,
 * 413 `QUOTA_EXCEEDED` past `LIBRARY_LIMITS.papers`, 502 when the sources do not answer.
 */
export const librarySaveApi = endpoint<{
  body: z.infer<typeof librarySaveBody>;
  res: { item: SavedWorkView };
}>()({ method: 'POST', path: '/api/research/library' });

/** Whether a paper is saved, and its state: `null` when it is not. */
export const libraryItemApi = endpoint<{
  query: z.infer<typeof libraryItemQuery>;
  res: { item: SavedWorkView | null };
}>()({ method: 'GET', path: '/api/research/library/item' });

/**
 * Change a saved paper's tags, note, status or last page (each optional; `lastPage: null` clears it). Tags are
 * trimmed and deduplicated ignoring case; a tag already used elsewhere in the library takes the casing it has there.
 * 404 when the paper is not saved.
 */
export const libraryUpdateApi = endpoint<{
  body: z.infer<typeof libraryUpdateBody>;
  res: { item: SavedWorkView };
}>()({ method: 'PATCH', path: '/api/research/library/item' });

/** Remove a paper from the library. `removed` is false when it was not there. */
export const libraryRemoveApi = endpoint<{
  query: z.infer<typeof libraryItemQuery>;
  res: { removed: boolean };
}>()({ method: 'DELETE', path: '/api/research/library/item' });

/**
 * The library as a BibTeX, RIS or CSL-JSON file (bytes, not JSON), as an attachment named
 * `rmh-research-library.<ext>`. Filtered by `tag`, `status` or a comma list of `ids`; oldest saved first. Link to
 * `libraryExportUrl(...)` from `library-actions.ts`, or fetch it, rather than calling `api()`.
 */
export const libraryExportApi = endpoint<{
  query: z.infer<typeof libraryExportQuery>;
  res: Blob;
}>()({ method: 'GET', path: '/api/research/library/export' });
