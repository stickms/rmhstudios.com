/**
 * The search parameters of the research pages, parsed by hand.
 *
 * A route's `validateSearch` stays in the client entry (only its component is split out), so anything this file
 * imports is downloaded by every page on the site: no zod, no data, only these few parsers.
 */

import type { SearchSource, TypeFilter } from './scholar/sources';

export type ResearchKind = 'works' | 'authors';
/** Which index a search asks; absent means the joined list ('all'). */
export type ResearchSource = SearchSource;
export type ResearchSort = 'relevance' | 'cited' | 'newest';
/** A type filter; absent means any type. */
export type ResearchType = Exclude<TypeFilter, 'any'>;

const SOURCES: readonly Exclude<SearchSource, 'all'>[] = ['openalex', 'crossref', 'pubmed', 'europepmc', 'arxiv', 'datacite'];
/** A type the understood search can filter on: every `ResearchType`, and reviews (OpenAlex only). */
export type ResearchFindType = ResearchType | 'review';
/** A filter the reading set, by the name the page removes it with (`drop=`). */
export type ResearchDrop = 'institution' | 'person' | 'coauthor' | 'venue' | 'field' | 'years' | 'type' | 'oa' | 'sort';

const TYPES: readonly ResearchFindType[] = ['article', 'review', 'preprint', 'book', 'dataset', 'software'];
const DROPS: readonly ResearchDrop[] = ['institution', 'person', 'coauthor', 'venue', 'field', 'years', 'type', 'oa', 'sort'];

export interface ResearchSearch {
  q?: string;
  kind?: ResearchKind;
  /** Never 'all': the default stays out of the URL. */
  source?: Exclude<SearchSource, 'all'>;
  type?: ResearchFindType;
  page?: number;
  from?: number;
  to?: number;
  /** A plain 1, so the address reads `oa=1` (a string "1" would be written `oa=%221%22`). */
  oa?: 1;
  sort?: ResearchSort;
  /** An OpenAlex field id, 11 to 36. */
  field?: number;
  /** An OpenAlex institution id (`I…`) the reader chose. */
  institution?: string;
  /** An OpenAlex author id (`A…`) the reader chose. */
  author?: string;
  /** An OpenAlex source id (`S…`) the reader chose. */
  venue?: string;
  /** Filters read from the words that the reader removed: a comma list in a fixed order, no repeats. */
  drop?: string;
  /** '0': search the words exactly as typed. Reading them is the default and stays out of the URL. */
  interpret?: '0';
}

/** An OpenAlex id of one kind (`I`, `A` or `S` and 2 to 12 digits), upper-cased, as `findQuery` takes it. */
function entityId(v: unknown, letter: 'I' | 'A' | 'S'): string | undefined {
  if (typeof v !== 'string') return undefined;
  const id = v.trim().toUpperCase();
  return id.startsWith(letter) && /^[IAS]\d{2,12}$/.test(id) ? id : undefined;
}

/** The `drop` list as the keys it names, unknown ones left out. */
export function dropKeys(drop: string | undefined): ResearchDrop[] {
  const named = new Set((drop ?? '').split(',').map((k) => k.trim()));
  return DROPS.filter((k) => named.has(k));
}

function str(v: unknown, max: number): string | undefined {
  if (typeof v !== 'string' && typeof v !== 'number') return undefined;
  const s = String(v).trim().slice(0, max);
  return s ? s : undefined;
}

function int(v: unknown, min: number, max: number): number | undefined {
  const n = typeof v === 'number' ? v : typeof v === 'string' && /^\d{1,5}$/.test(v.trim()) ? Number(v) : NaN;
  return Number.isInteger(n) && n >= min && n <= max ? n : undefined;
}

function oneOf<T extends string>(v: unknown, options: readonly T[]): T | undefined {
  return typeof v === 'string' && (options as readonly string[]).includes(v) ? (v as T) : undefined;
}

/** `/rmh-research/search`: every key optional, every unknown or malformed value dropped. */
export function parseResearchSearch(raw: Record<string, unknown>): ResearchSearch {
  const out: ResearchSearch = {};
  const q = str(raw.q, 300);
  if (q) out.q = q;
  const kind = oneOf(raw.kind, ['works', 'authors'] as const);
  if (kind) out.kind = kind;
  // 'all' is the default and is left out of the URL, as is the pass (the page asks passes itself).
  const source = oneOf(raw.source, SOURCES);
  if (source) out.source = source;
  const type = oneOf(raw.type, TYPES);
  if (type) out.type = type;
  const page = int(raw.page, 2, 50);
  if (page) out.page = page;
  const from = int(raw.from, 1500, 2100);
  if (from) out.from = from;
  const to = int(raw.to, 1500, 2100);
  if (to) out.to = to;
  if (raw.oa === '1' || raw.oa === 1 || raw.oa === true) out.oa = 1;
  const sort = oneOf(raw.sort, ['relevance', 'cited', 'newest'] as const);
  if (sort && sort !== 'relevance') out.sort = sort;
  const field = int(raw.field, 11, 36);
  if (field) out.field = field;
  // The ids are checked by shape here and by the index on the server; a malformed one never reaches the API.
  const institution = entityId(raw.institution, 'I');
  if (institution) out.institution = institution;
  const author = entityId(raw.author, 'A');
  if (author) out.author = author;
  const venue = entityId(raw.venue, 'S');
  if (venue) out.venue = venue;
  const drop = dropKeys(typeof raw.drop === 'string' ? raw.drop : undefined).join(',');
  if (drop) out.drop = drop;
  if (raw.interpret === '0' || raw.interpret === 0) out.interpret = '0';
  return out;
}

export interface RegisterSearch {
  field?: number;
  page?: number;
}

/** `/rmh-research/authors`: the register's field filter and page. */
export function parseRegisterSearch(raw: Record<string, unknown>): RegisterSearch {
  const out: RegisterSearch = {};
  const field = int(raw.field, 11, 36);
  if (field) out.field = field;
  const page = int(raw.page, 2, 50);
  if (page) out.page = page;
  return out;
}

export type LibraryStatus = 'to_read' | 'reading' | 'done';
export type LibraryOrder = 'added' | 'updated' | 'year' | 'title';

export interface LibrarySearch {
  q?: string;
  tag?: string;
  status?: LibraryStatus;
  /** Absent means the library's own order, most recently touched first. */
  sort?: LibraryOrder;
  /** Absent means the first page of the list; at most the fiftieth. */
  page?: number;
  /** The page opened in place of the list: how the saved papers connect, as lists (`connections`) or a map (`map`), or the export and watches (`export`). */
  view?: 'connections' | 'map' | 'export';
}

/** `/rmh-research/library`: the reader's words, tag, how far along, and order. */
export function parseLibrarySearch(raw: Record<string, unknown>): LibrarySearch {
  const out: LibrarySearch = {};
  const q = str(raw.q, 200);
  if (q) out.q = q;
  const tag = str(raw.tag, 40);
  if (tag) out.tag = tag;
  const status = oneOf(raw.status, ['to_read', 'reading', 'done'] as const);
  if (status) out.status = status;
  const sort = oneOf(raw.sort, ['added', 'year', 'title'] as const);
  if (sort) out.sort = sort;
  const page = int(raw.page, 2, 50);
  if (page) out.page = page;
  const view = oneOf(raw.view, ['connections', 'map', 'export'] as const);
  if (view) out.view = view;
  return out;
}

export interface TopicSearch {
  /** The member's words, matched against OpenAlex's keywords and topics for free. */
  q?: string;
  /** Up to three picks, a comma list of topic ids and keyword slugs (the server checks them again). */
  pick?: string;
  /** Absent means most cited first. */
  order?: 'newest';
  /** Absent means the first page; at most the fourth. */
  page?: 2 | 3 | 4;
}

/** `/rmh-research/topics`: the words, the picks, the order and the page. */
export function parseTopicSearch(raw: Record<string, unknown>): TopicSearch {
  const out: TopicSearch = {};
  const q = str(raw.q, 120);
  if (q) out.q = q;
  const pick = typeof raw.pick === 'string' ? raw.pick.trim() : '';
  if (/^(?:T\d{1,6}|[a-z0-9-]{2,80})(?:,(?:T\d{1,6}|[a-z0-9-]{2,80})){0,2}$/.test(pick)) out.pick = pick;
  if (raw.order === 'newest') out.order = 'newest';
  const page = Number(raw.page);
  if (page === 2 || page === 3 || page === 4) out.page = page;
  return out;
}

export interface RIndexSearch {
  /** The researcher the function is read for: an OpenAlex author id, `A` and 4 to 12 digits. */
  id?: string;
}

/** `/rmh-research/r-index`: the function's argument, or nothing (the page then demonstrates the definition). */
export function parseRIndexSearch(raw: Record<string, unknown>): RIndexSearch {
  const id = typeof raw.id === 'string' ? raw.id.trim() : '';
  return /^A\d{4,12}$/.test(id) ? { id } : {};
}
