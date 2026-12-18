/**
 * What the search page shows of an understood search (`GET /api/research/find`), as pure values: the line that says
 * how the question was read, the lab, and the filter lists. Every choice is the address it leads to, so each one is a
 * link, Back undoes it, and the page writes only words (`t()`) around these values.
 *
 * Two rules hold throughout. A filter the reading set from the words is removed by naming it in `drop`; a filter the
 * reader set in the address is removed by taking its parameter out. And a name the index could not confirm is never
 * applied here: it is offered, with what the index has, for the reader to pick.
 */
import type {
  AppliedFilters,
  FacetScope,
  FilterKey,
  FindResponse,
  FindType,
  LabAnswer,
  Understood,
  Unmatched,
} from '@/lib/rmh-research/find.contract';
import { dropKeys, type ResearchSearch } from '@/lib/rmh-research/params';
import { SORTS_BY_SOURCE, sortFor, TYPES_BY_SOURCE, typeFor, type SearchSource } from '@/lib/rmh-research/scholar/sources';
import type { ResearcherSummary, WorkSort, YearCount } from '@/lib/rmh-research/scholar/types';

/** The address parameters each filter is carried by. */
const PARAMS: Record<FilterKey, readonly (keyof ResearchSearch)[]> = {
  institution: ['institution'],
  person: ['author'],
  // Only ever set by the reading, so it has no parameter of its own: it is removed by `drop`.
  coauthor: [],
  venue: ['venue'],
  field: ['field'],
  years: ['from', 'to'],
  type: ['type'],
  oa: ['oa'],
  sort: ['sort'],
};

/** A search with its absent keys and its page taken out: any change of filter starts at page one. */
function tidy(s: ResearchSearch): ResearchSearch {
  const next: ResearchSearch = { ...s };
  delete next.page;
  for (const k of Object.keys(next) as (keyof ResearchSearch)[]) if (next[k] === undefined) delete next[k];
  return next;
}

function withDrop(s: ResearchSearch, keys: readonly FilterKey[]): ResearchSearch {
  const next = { ...s };
  // `dropKeys` puts the list in one fixed order, so the same set of removals is always the same address.
  const drop = dropKeys(keys.join(',')).join(',');
  if (drop) next.drop = drop;
  else delete next.drop;
  return next;
}

/** The search with a filter set by the reader. A filter set this way is no longer one the reader removed. */
export function setFilter(s: ResearchSearch, key: FilterKey, patch: Partial<ResearchSearch>): ResearchSearch {
  const next: ResearchSearch = { ...s };
  for (const p of PARAMS[key]) delete next[p];
  Object.assign(next, patch);
  return tidy(withDrop(next, dropKeys(s.drop).filter((k) => k !== key)));
}

/**
 * The search with a filter removed: its parameters leave the address, and when the reading set it from the words
 * (`inferred`), it is named in `drop` so the next reading leaves it off.
 */
export function removeFilter(s: ResearchSearch, key: FilterKey, inferred: readonly FilterKey[]): ResearchSearch {
  const next: ResearchSearch = { ...s };
  for (const p of PARAMS[key]) delete next[p];
  const dropped = dropKeys(s.drop);
  return tidy(inferred.includes(key) && !dropped.includes(key) ? withDrop(next, [...dropped, key]) : next);
}

/** The words exactly as typed: no reading, so nothing the reading or the reader's picks added. */
export function exactWords(s: ResearchSearch): ResearchSearch {
  const next: ResearchSearch = { ...s, interpret: '0' };
  delete next.drop;
  delete next.institution;
  delete next.author;
  delete next.venue;
  return tidy(next);
}

/**
 * Whether the question's own words carry years ("since 2020"), whoever set the range that is applied. A range the
 * reader typed over those words is `from: 'param'`, so `filters.inferred` does not name it; the reading still would
 * on the next request unless `drop` says otherwise.
 */
export function yearsInWords(find: Pick<FindResponse, 'understood' | 'reading' | 'filters'>): boolean {
  const r = find.reading.years;
  return find.filters.inferred.includes('years') || find.understood.some((u) => u.kind === 'years' && u.from === 'query') || r.from != null || r.to != null;
}

/** The filters the words would set again on the next request: `inferred`, and the years when the words carry them. */
export function inferredOf(find: Pick<FindResponse, 'understood' | 'reading' | 'filters'>): FilterKey[] {
  const inferred = find.filters.inferred;
  return yearsInWords(find) && !inferred.includes('years') ? [...inferred, 'years'] : inferred;
}

// ── how the question was read ───────────────────────────────────────────────

/** Someone or somewhere the index offers for a name it could not settle on. */
export interface ReadChoice {
  id: string;
  name: string;
  hint: string | null;
  works: number;
  /** People only. */
  citations: number | null;
  /** The search with this one applied. */
  search: ResearchSearch;
}

export interface ReadItem {
  key: string;
  kind: Understood['kind'];
  /** 'suggested': the words name it, nothing cued it, so it is offered and not applied. */
  status: Understood['status'] | 'suggested';
  /** A proper noun from the index, the reader's own words, or a code the page words (`type`, `sort`, `oa`). */
  value: string;
  /** The reader's words for it, when they differ from `value`. */
  text: string | null;
  role: 'head' | 'author' | 'coauthor' | null;
  /** `years` only: the range the value says. */
  years: { from: number | null; to: number | null } | null;
  /** One press applies it (a recognised or suggested entity). */
  apply: ResearchSearch | null;
  /** One press removes it (an applied filter). */
  remove: ResearchSearch | null;
  /** Why a name was not applied. */
  reason: Unmatched['reason'] | null;
  choices: ReadChoice[];
}

export interface ReadView {
  items: ReadItem[];
  /** "Search these exact words", when a reading was made. */
  exact: ResearchSearch | null;
  /** The reading switched back on, when the address switched it off. */
  reread: ResearchSearch | null;
}

const FILTER_OF: Partial<Record<Understood['kind'], FilterKey>> = {
  institution: 'institution',
  person: 'person',
  venue: 'venue',
  field: 'field',
  years: 'years',
  type: 'type',
  oa: 'oa',
  sort: 'sort',
};

/** '2020-' is from 2020, '-2019' until 2019, '2015-2020' both, '2020' that year. */
export function yearsOf(value: string): { from: number | null; to: number | null } | null {
  const m = /^(\d{4})?(-)?(\d{4})?$/.exec(value.trim());
  if (!m || (!m[1] && !m[3])) return null;
  const from = m[1] ? Number(m[1]) : null;
  const to = m[3] ? Number(m[3]) : m[2] ? null : from;
  return { from, to };
}

/** The parameters an entity is applied with, or null for one the address cannot carry. */
function entityPatch(kind: Understood['kind'], id: string | null): { key: FilterKey; patch: Partial<ResearchSearch> } | null {
  if (!id) return null;
  if (kind === 'institution') return { key: 'institution', patch: { institution: id } };
  if (kind === 'person') return { key: 'person', patch: { author: id } };
  if (kind === 'venue') return { key: 'venue', patch: { venue: id } };
  if (kind === 'field') {
    const n = Number(id);
    return Number.isInteger(n) && n >= 11 && n <= 36 ? { key: 'field', patch: { field: n } } : null;
  }
  return null;
}

function choicesOf(s: ResearchSearch, u: Unmatched): ReadChoice[] {
  const people = (u.people ?? []).map((p) => ({
    id: p.id,
    name: p.name,
    hint: p.hint,
    works: p.works,
    citations: p.citations,
    search: setFilter(s, 'person', { author: p.id }),
  }));
  const institutions = (u.institutions ?? []).map((i) => ({
    id: i.id,
    name: i.name,
    hint: i.hint,
    works: i.works,
    citations: null,
    search: setFilter(s, 'institution', { institution: i.id }),
  }));
  return [...people, ...institutions];
}

const sameWords = (a: string | null, b: string | null) => (a ?? '').trim().toLowerCase() === (b ?? '').trim().toLowerCase();

/**
 * The reading, item by item, in the order the answer gives it. Nothing is shown for a question that was only words
 * (one topic equal to what was typed), and nothing about who or what made the reading.
 */
export function readView(s: ResearchSearch, find: FindResponse): ReadView {
  const inferred = inferredOf(find);
  const left = [...find.unmatched];
  const items: ReadItem[] = find.understood.map((u, i) => {
    // A second person the reading applied is its own filter. One the reader picked is the address's `author`, and
    // taking it out must not also drop the head the reading set.
    const picked = u.role === 'coauthor' && u.from === 'param';
    const filter = u.role === 'coauthor' && !picked ? 'coauthor' : FILTER_OF[u.kind];
    const at = left.findIndex((x) => x.kind === u.kind && (sameWords(x.text, u.text) || sameWords(x.text, u.value)));
    const un = at >= 0 && (u.status === 'ambiguous' || u.status === 'unmatched') ? left.splice(at, 1)[0] : undefined;
    const entity = u.status === 'recognised' ? entityPatch(u.kind, u.id) : null;
    return {
      key: `${u.kind}-${i}`,
      kind: u.kind,
      status: u.status,
      value: u.value,
      text: u.text && !sameWords(u.text, u.value) ? u.text : null,
      role: u.role ?? null,
      years: u.kind === 'years' ? yearsOf(u.value) : null,
      apply: entity ? setFilter(s, entity.key, entity.patch) : null,
      remove: u.status === 'applied' && filter ? removeFilter(s, filter, picked ? [] : inferred) : un?.reason === 'unknown-id' && filter ? removeFilter(s, filter, []) : null,
      reason: un?.reason ?? (u.status === 'unmatched' ? 'none' : u.status === 'ambiguous' ? 'several' : null),
      choices: un ? choicesOf(s, un) : [],
    };
  });
  // A name reported without a line of its own (a reading that was not applied) still gets said.
  left.forEach((u, i) =>
    items.push({
      key: `un-${u.kind}-${i}`,
      kind: u.kind,
      status: u.reason === 'none' || u.reason === 'unknown-id' ? 'unmatched' : 'ambiguous',
      value: u.text,
      text: null,
      role: null,
      years: null,
      apply: null,
      remove: u.reason === 'unknown-id' ? removeFilter(s, FILTER_OF[u.kind] ?? 'person', []) : null,
      reason: u.reason,
      choices: choicesOf(s, u),
    }),
  );
  // An entity the reading already lists (recognised, with its own Apply) is not offered a second time.
  const listed = new Set(find.understood.filter((u) => u.id).map((u) => `${u.kind}:${u.id}`));
  find.suggestions.forEach((g, i) => {
    if (listed.has(`${g.kind}:${g.id}`)) return;
    items.push({
      key: `sug-${g.kind}-${i}`,
      kind: g.kind,
      status: 'suggested',
      value: g.name,
      text: sameWords(g.text, g.name) ? null : g.text,
      role: null,
      years: null,
      apply: setFilter(s, 'institution', { institution: g.id }),
      remove: null,
      reason: null,
      choices: [],
    });
  });
  const off = s.interpret === '0';
  const onlyWords = items.every((it) => it.kind === 'topic' && it.status === 'applied' && sameWords(it.value, s.q ?? ''));
  const reread: ResearchSearch = { ...s };
  delete reread.interpret;
  return {
    items: onlyWords ? [] : items,
    exact: !off && find.readBy !== 'none' && !onlyWords ? exactWords(s) : null,
    reread: off ? tidy(reread) : null,
  };
}

// ── the lab ─────────────────────────────────────────────────────────────────

export interface LabView {
  head: LabAnswer['head'];
  /** The institution the papers are filtered to, by name; null when the reader named none. */
  institution: string | null;
  /** The head's papers in the list (at the institution, when one is named). Null when the list was not counted. */
  papers: number | null;
  counted: LabAnswer['counted'];
  coauthors: LabAnswer['coauthors'];
  /** "from N of M papers", and the order those N were taken in. Null when no paper could be counted. */
  basis: { papers: number; total: number; sort: WorkSort } | null;
}

/** The lab as the index can tell it. The co-authors are co-authorship counted over `basis`, never a membership list. */
export function labView(find: FindResponse): LabView | null {
  const lab = find.lab;
  if (!lab) return null;
  return {
    head: lab.head,
    institution: lab.institution?.name ?? null,
    // The ten titles of a resting list are not a count of the papers.
    papers: lab.basis.total || (find.mode !== 'top' && find.search.exactTotal ? find.search.total : null),
    counted: lab.counted,
    coauthors: lab.coauthors,
    basis: lab.basis.papers > 0 ? { papers: lab.basis.papers, total: Math.max(lab.basis.total, lab.basis.papers), sort: lab.basis.sort } : null,
  };
}

/** The researchers the question names, without the lab's head (who is shown with the lab). */
export function namedPeople(find: FindResponse): ResearcherSummary[] {
  if (find.search.kind === 'authors') return [];
  const head = find.lab?.head.id;
  return find.people.filter((p) => p.id !== head);
}

// ── the filters ─────────────────────────────────────────────────────────────

export interface FacetOption {
  id: string;
  /** A proper noun from the index. Null where the page words the option from `id`. */
  name: string | null;
  /** Null when the answer does not count this option. */
  count: number | null;
  on: boolean;
  /** Pressed: an option that is on is removed, one that is off is applied. */
  search: ResearchSearch;
}

export interface FacetGroup {
  key: 'type' | 'oa' | 'field' | 'institution' | 'author' | 'venue';
  /** What the counts are of: every matching work in the index, or the rows of this answer. Null with no counts. */
  scope: FacetScope | null;
  options: FacetOption[];
}

export interface FilterView {
  years: { values: YearCount[]; scope: FacetScope; from: number | null; to: number | null; inWords: boolean };
  groups: FacetGroup[];
  /** How many filters are on, for the folded heading. */
  on: number;
}

const INDEX_TYPES: readonly FindType[] = ['article', 'review', 'preprint', 'book', 'dataset'];

/** The types a reader can choose here: reviews only where OpenAlex answers, as the endpoint applies them. */
function typesFor(find: FindResponse): FindType[] {
  const f = find.filters;
  const base: FindType[] =
    find.mode === 'index' || find.mode === 'top' || f.source === 'openalex'
      ? [...INDEX_TYPES]
      : TYPES_BY_SOURCE[f.source].filter((ty): ty is Exclude<typeof ty, 'any'> => ty !== 'any');
  if (f.type !== 'any' && !base.includes(f.type)) base.push(f.type);
  return base;
}

/** The orders a reader can choose: a list with no words has no relevance to order by. */
export function sortsFor(filters: AppliedFilters): WorkSort[] {
  const sorts = SORTS_BY_SOURCE[filters.source].filter((o) => o !== 'relevance' || filters.q !== '' || filters.sort === 'relevance');
  return sorts.includes(filters.sort) ? sorts : [...sorts, filters.sort];
}

/** The search with an order chosen. Relevance is the address's default, so it is asked for by leaving the order off. */
export function sortSearch(s: ResearchSearch, filters: AppliedFilters, sort: WorkSort): ResearchSearch {
  return sort === 'relevance' ? removeFilter(s, 'sort', filters.inferred) : setFilter(s, 'sort', { sort });
}

/** The year range a reader applied. A cleared range removes the filter, the reading's own included. */
export function yearsSearch(
  s: ResearchSearch,
  filters: AppliedFilters,
  from: number | undefined,
  to: number | undefined,
  /** The question's own words carry years (`yearsInWords`): clearing the range must also tell the reading to leave them. */
  inWords = false,
): ResearchSearch {
  // One address: no range, and the words' years named in `drop`, so no second reading puts them back.
  if (from == null && to == null) return removeFilter(s, 'years', inWords && !filters.inferred.includes('years') ? [...filters.inferred, 'years'] : filters.inferred);
  return setFilter(s, 'years', { ...(from != null ? { from } : {}), ...(to != null ? { to } : {}) });
}

/**
 * The filter lists: what is applied (from `filters`, the truth of the answer, never from the address alone) and what
 * the answer counted. Groups with nothing to choose and nothing applied are left out.
 */
export function filterView(s: ResearchSearch, find: FindResponse): FilterView {
  const f = find.filters;
  const fc = find.facets;
  const inferred = inferredOf(find);
  const groups: FacetGroup[] = [];

  const typeCounts = new Map(fc.types.values.map((v) => [v.type, v.count]));
  const types = typesFor(find);
  if (types.length > 0) {
    groups.push({
      key: 'type',
      scope: fc.types.values.length ? fc.types.scope : null,
      options: [
        { id: 'any', name: null, count: null, on: f.type === 'any', search: removeFilter(s, 'type', inferred) },
        ...types.map((ty) => ({
          id: ty,
          name: null,
          count: typeCounts.get(ty) ?? null,
          on: f.type === ty,
          search: f.type === ty ? removeFilter(s, 'type', inferred) : setFilter(s, 'type', { type: ty }),
        })),
      ],
    });
  }

  groups.push({
    key: 'oa',
    scope: fc.openAccess ? fc.openAccess.scope : null,
    options: [
      {
        id: 'open',
        name: null,
        count: fc.openAccess ? fc.openAccess.open : null,
        on: f.oa,
        search: f.oa ? removeFilter(s, 'oa', inferred) : setFilter(s, 'oa', { oa: '1' }),
      },
    ],
  });

  const fields: FacetOption[] = fc.fields.values
    .filter((v) => v.field.id !== f.field?.id)
    .map((v) => ({ id: String(v.field.id), name: v.field.name, count: v.count, on: false, search: setFilter(s, 'field', { field: v.field.id }) }));
  if (f.field) {
    const count = fc.fields.values.find((v) => v.field.id === f.field?.id)?.count ?? null;
    fields.unshift({ id: String(f.field.id), name: f.field.name, count, on: true, search: removeFilter(s, 'field', inferred) });
  }
  if (fields.length) groups.push({ key: 'field', scope: fc.fields.values.length ? fc.fields.scope : null, options: fields });

  const places: FacetOption[] = fc.institutions.values
    .filter((v) => v.id !== f.institution?.id)
    .map((v) => ({ id: v.id, name: v.name, count: v.count, on: false, search: setFilter(s, 'institution', { institution: v.id }) }));
  if (f.institution) {
    const count = fc.institutions.values.find((v) => v.id === f.institution?.id)?.count ?? null;
    places.unshift({ id: f.institution.id ?? 'institution', name: f.institution.name, count, on: true, search: removeFilter(s, 'institution', inferred) });
  }
  if (places.length) groups.push({ key: 'institution', scope: fc.institutions.values.length ? fc.institutions.scope : null, options: places });

  if (f.author) {
    const options: FacetOption[] = [{ id: f.author.id, name: f.author.name, count: null, on: true, search: removeFilter(s, 'person', inferred) }];
    if (f.coauthor) {
      const read = inferred.includes('coauthor');
      options.push({ id: f.coauthor.id, name: f.coauthor.name, count: null, on: true, search: read ? removeFilter(s, 'coauthor', inferred) : removeFilter(s, 'person', []) });
    }
    groups.push({ key: 'author', scope: null, options });
  }
  if (f.venue) {
    groups.push({ key: 'venue', scope: null, options: [{ id: f.venue.id, name: f.venue.name, count: null, on: true, search: removeFilter(s, 'venue', inferred) }] });
  }

  const works = find.search.kind === 'works' ? find.search : null;
  const years = fc.years.values.length
    ? { values: fc.years.values, scope: fc.years.scope }
    : { values: works?.years ?? [], scope: (works?.yearsScope === 'index' ? 'index' : 'results') as FacetScope };
  const on = [f.type !== 'any', f.oa, !!f.field, !!f.institution, !!f.author, !!f.venue, f.from != null || f.to != null].filter(Boolean).length;
  return { years: { ...years, from: f.from, to: f.to, inWords: yearsInWords(find) }, groups, on };
}

/**
 * Every filter taken off in one address: the parameters leave, and each one the words would set again is named in
 * `drop`. The question's own words and the kind of list stay.
 */
export function clearFilters(s: ResearchSearch, find: FindResponse | null): ResearchSearch {
  const next: ResearchSearch = { ...s };
  for (const k of ['type', 'oa', 'from', 'to', 'field', 'institution', 'author', 'venue', 'sort', 'source', 'drop'] as const) delete next[k];
  const named = find ? inferredOf(find) : [];
  return tidy(named.length ? withDrop(next, named) : next);
}

/** One bar of the years figure: a run of years, with the range it applies when pressed. */
export interface YearBucket {
  /** The first year, as the bar's label. */
  label: string;
  from: number;
  to: number;
  count: number;
}

/**
 * The years as at most `max` bars: one year each when they fit, else runs of 2, 5, 10 or 20 years. Years after
 * `lastYear` (a work dated ahead of its issue) are left out, and so are runs before the first year with papers.
 */
export function yearBuckets(values: readonly YearCount[], lastYear: number, max = 14): YearBucket[] {
  const years = values.filter((v) => v.year <= lastYear && v.count > 0).sort((a, b) => a.year - b.year);
  const first = years[0];
  const last = years[years.length - 1];
  if (!first || !last) return [];
  const span = last.year - first.year + 1;
  const size = [1, 2, 5, 10, 20, 50].find((n) => Math.ceil(span / n) <= max) ?? 50;
  // Runs end on the last year with papers, so the newest bar is never a partial run of empty years.
  const start = last.year - Math.ceil(span / size) * size + 1;
  const out: YearBucket[] = [];
  for (let from = start; from <= last.year; from += size) {
    const to = Math.min(last.year, from + size - 1);
    const count = years.filter((v) => v.year >= from && v.year <= to).reduce((n, v) => n + v.count, 0);
    out.push({ label: String(from), from, to, count });
  }
  return out;
}

/** The search with one key changed and the page reset (a new filter starts at page one). */
export function withKey(s: ResearchSearch, patch: Partial<ResearchSearch>): ResearchSearch {
  return tidy({ ...s, ...patch });
}

/** The search after a new index is picked: the sort, type and field it cannot serve are dropped. */
export function withSource(s: ResearchSearch, source: SearchSource): ResearchSearch {
  const sort = sortFor(source, s.sort ?? 'relevance');
  // Reviews are filtered only where OpenAlex answers.
  const type = s.type === 'review' ? (source === 'openalex' ? 'review' : 'any') : typeFor(source, s.type ?? 'any');
  return withKey(s, {
    source: source === 'all' ? undefined : source,
    sort: sort === 'relevance' ? undefined : sort,
    type: type === 'any' ? undefined : type,
    // The field narrows OpenAlex natively and routes the joined list; the other indexes cannot take it.
    field: source === 'all' || source === 'openalex' ? s.field : undefined,
  });
}

/** The same question asked of researchers: the paper filters do not apply to a list of people. */
export function toResearchers(s: ResearchSearch): ResearchSearch {
  const next: ResearchSearch = { ...s, kind: 'authors' };
  for (const k of ['source', 'type', 'sort', 'oa', 'from', 'to', 'field', 'institution', 'author', 'venue', 'drop'] as const) delete next[k];
  return tidy(next);
}

/** The same question asked of papers again. */
export function toPapers(s: ResearchSearch): ResearchSearch {
  return withKey(s, { kind: undefined });
}
