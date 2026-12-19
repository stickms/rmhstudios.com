/**
 * The place at /rmh-research/search?q=..., as data: one page of results as sheets on the wall. A paper is a leaf, and
 * for `kind=authors` a researcher is. The choices hang first and are at most four: the two other orders, "Free to
 * read" (current when it is on, and clicking it clears it) and "Researchers named q", or for a list of researchers the
 * one way back to the papers. The next page of results is reached through height (`next`), the one before it through
 * `prev`, each titled with the real range. Everything else the page carried (the filters, what the words were read as,
 * the researchers the words named, the citations, the sources) is in the flat document only.
 *
 * Pure: the page hands in the answer's rows as entries and the words, and gets the `Place` the wall hangs. A failed or
 * empty answer is one sheet carrying the existing sentence, and a place still asking has no sheets (the room hangs
 * blanks). The sheets stay within `placeCapacity`, and a list longer than that is a page of its own through `next`.
 * The search is never started from here: the place is data, and a hover or a scroll only ever reads it.
 */
import type { FindResponse } from '@/lib/rmh-research/find.contract';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { SORTS_BY_SOURCE, type SearchSource } from '@/lib/rmh-research/scholar/sources';
import type { ResearcherSummary, WorkSort } from '@/lib/rmh-research/scholar/types';
import { inferredOf, removeFilter, setFilter, sortsFor, sortSearch, toPapers, toResearchers, withKey } from '../find-view';
import { placeIdOf, rankOf } from '../silo/place';
import type { SiloEntry } from '../silo/silo-data';
import { PLACE_CHOICES_MAX, PLACE_ROWS, placeCapacity } from '../silo/silo-math';
import type { Place, PlaceLink, PlaceSheet } from '../silo/silo-types';

export const RESULTS_PATH = '/rmh-research/search';
const LOBBY = '/rmh-research';

/** The address of a search: every filter is in it, so a sheet that leads to a state of the list is a link. */
export function searchHref(s: ResearchSearch): string {
  const p = new URLSearchParams();
  const put = (k: string, v: string | number | undefined) => {
    if (v !== undefined && v !== '') p.set(k, String(v));
  };
  put('q', s.q);
  put('kind', s.kind);
  put('source', s.source);
  put('type', s.type);
  put('page', s.page && s.page > 1 ? s.page : undefined);
  put('from', s.from);
  put('to', s.to);
  put('oa', s.oa);
  put('sort', s.sort);
  put('field', s.field);
  put('institution', s.institution);
  put('author', s.author);
  put('venue', s.venue);
  put('drop', s.drop);
  put('interpret', s.interpret);
  const q = p.toString();
  return q ? `${RESULTS_PATH}?${q}` : RESULTS_PATH;
}

/** A choice before it is a sheet: where it leads, as a search. */
export interface ResultsChoice {
  id: string;
  /** The small label at the head of the sheet ("Sort"). */
  kind: string;
  title: string;
  search: ResearchSearch;
  /** In force: ruled box round the title, and clicking it clears it. */
  current?: boolean;
}

export interface ChoiceWords {
  sort: string;
  sortNames: Record<WorkSort, string>;
  openAccess: string;
  freeOnly: string;
  show: string;
  /** "Researchers named Hinton". */
  researchers(q: string): string;
  /** "Papers matching Hinton". */
  papers(q: string): string;
}

/**
 * Whether the words could name a person: two to four words, each beginning with a capital. Used only when the
 * understood search did not answer, since its own lookup of researchers is better evidence than the look of a string.
 */
export function plausiblePerson(q: string): boolean {
  const words = q.trim().split(/\s+/).filter(Boolean);
  return words.length >= 2 && words.length <= 4 && words.every((w) => /^\p{Lu}[\p{L}.'’-]*$/u.test(w));
}

/**
 * The choices of a results place, at most `PLACE_CHOICES_MAX`: every order the source has, with the one in force
 * `current`; "Free to read" (current when on, and clicking it clears it); and "Researchers named q" only when the words
 * could name someone (`people`: the lookup returned a researcher, else how the words look). `find` is the understood
 * answer, null when the plain search answered.
 */
export function resultsChoices(s: ResearchSearch, find: FindResponse | null, w: ChoiceWords, people = plausiblePerson(s.q ?? '')): ResultsChoice[] {
  const q = s.q ?? '';
  if (s.kind === 'authors') return [{ id: 'papers', kind: w.show, title: w.papers(q), search: toPapers(s) }];
  const source: SearchSource = find?.filters.source ?? s.source ?? 'all';
  const sort: WorkSort = find ? find.filters.sort : (s.sort ?? 'relevance');
  const sorts = find ? sortsFor(find.filters) : SORTS_BY_SOURCE[source];
  const inferred = find ? inferredOf(find) : [];
  const oaOn = find ? find.filters.oa : !!s.oa;
  const orders = sorts.map(
    (o): ResultsChoice => ({
      id: `sort-${o}`,
      kind: w.sort,
      title: w.sortNames[o],
      current: o === sort,
      search: find ? sortSearch(s, find.filters, o) : withKey(s, { sort: o === 'relevance' ? undefined : o }),
    }),
  );
  // The researchers come before free to read: a name typed is a name looked up, and the wall holds four choices unless it is made wider.
  return [
    ...orders,
    ...(people ? [{ id: 'researchers', kind: w.show, title: w.researchers(q), search: toResearchers(s) }] : []),
    { id: 'free', kind: w.openAccess, title: w.freeOnly, current: oaOn, search: oaOn ? removeFilter(s, 'oa', inferred) : setFilter(s, 'oa', { oa: 1 }) },
  ].slice(0, PLACE_CHOICES_MAX);
}

export interface ResearcherWords {
  researcher: string;
  field(id: number): string;
}

/** A researcher of a list of people, as a sheet that leads to their record. */
export function researcherEntry(r: ResearcherSummary, w: ResearcherWords): SiloEntry {
  const f = r.fields[0];
  const field = f ? w.field(f.id) || f.name : '';
  return {
    record: { id: `search:researcher:${r.id}`, kind: w.researcher, title: r.name, meta: r.institution?.name ?? '', ...(field ? { note: field } : {}), open: 'go' },
    target: { kind: 'researcher', id: r.id },
  };
}

export interface ResultsPlaceWords {
  /** "Results for Hinton", on the title sheet. */
  title: string;
  /** The line under it: how many, in what order. Empty while asking, failed or empty. */
  line: string;
  lobby: string;
  /** The existing sentences of a failed and of an empty answer. */
  failed: string;
  none: string;
  /** "Results 21 to 40". */
  range(from: number, to: number): string;
}

export interface ResultsPlaceInput {
  /** The address's search, with its words. */
  s: ResearchSearch;
  /** `ready` with no rows is the empty place. Asking (indexes still answering, an identifier on its way) is `loading`. */
  state: 'loading' | 'failed' | 'ready';
  /** This page's rows, papers or researchers, in order. */
  rows: readonly (SiloEntry | null)[];
  choices: readonly ResultsChoice[];
  paging: { page: number; perPage: number; total: number; hasNext: boolean };
}

/** The place of one page of results. */
export function resultsPlace(input: ResultsPlaceInput, w: ResultsPlaceWords): Place {
  const { s, paging } = input;
  const id = placeIdOf(RESULTS_PATH, { ...s }) ?? RESULTS_PATH;
  const page = Math.max(1, paging.page);
  const per = Math.max(1, paging.perPage);
  const rangeOf = (n: number): PlaceLink['title'] => {
    const from = (n - 1) * per + 1;
    const end = n * per;
    return w.range(from, paging.total >= from ? Math.min(paging.total, end) : end);
  };
  const prev: PlaceLink | undefined = page > 1 ? { href: searchHref({ ...s, page: page - 1 > 1 ? page - 1 : undefined }), title: rangeOf(page - 1) } : undefined;
  const next: PlaceLink | undefined = input.state === 'ready' && paging.hasNext ? { href: searchHref({ ...s, page: page + 1 }), title: rangeOf(page + 1) } : undefined;
  const place = (state: Place['state'], sheets: PlaceSheet[], line = ''): Place => ({
    id,
    title: w.title,
    line,
    back: [{ href: LOBBY, title: w.lobby }],
    ...(prev ? { prev } : {}),
    ...(next ? { next } : {}),
    sheets,
    state,
    rank: rankOf(id),
  });
  const single = (key: 'failed' | 'none', title: string): PlaceSheet[] => [
    { role: 'leaf', target: { kind: 'retry' }, record: { id: `search:${key}`, kind: '', title, meta: '', open: 'go' } },
  ];

  if (input.state === 'loading') return place('loading', []);
  if (input.state === 'failed') return place('failed', single('failed', w.failed));
  const seen = new Set<string>();
  const content: PlaceSheet[] = [];
  for (const e of input.rows) {
    if (!e || seen.has(e.record.id)) continue;
    seen.add(e.record.id);
    content.push({ record: e.record, target: e.target, role: e.target.kind === 'researcher' || e.target.kind === 'paper' || e.target.kind === 'external' ? 'leaf' : 'place' });
  }
  if (content.length === 0) return place('empty', single('none', w.none));
  const choices: PlaceSheet[] = input.choices.slice(0, PLACE_CHOICES_MAX).map((c) => ({
    role: 'choice',
    ...(c.current ? { current: true } : {}),
    target: { kind: 'href', href: searchHref(c.search) },
    record: { id: `search:choice:${c.id}`, kind: c.kind, title: c.title, meta: '', open: 'go' },
  }));
  const room = placeCapacity(PLACE_ROWS) - choices.length;
  return place('ready', [...choices, ...content.slice(0, room)], w.line);
}
