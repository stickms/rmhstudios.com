/**
 * The understood search: read the words, confirm the names in the index, run the right query, and say what was done.
 *
 * The order, and what each step may cost:
 *
 *  1. An identifier (DOI, PMID, arXiv id, OpenAlex id, ORCID), `kind=authors` and search syntax go to the present
 *     search untouched. No model, no lookup.
 *  2. The rules read the query (`rules.ts`), and the names they cued are looked up with free autocompletes
 *     (`resolve.server.ts`). A short question nobody cued is tried as a person and an institution in any order
 *     (`entities.server.ts`), on the words its constraints leave: this is what reads "mahmoud johns hopkins" and
 *     "hinton toronto since 2020" with no model configured. At most
 *     `MAX_LOOKUPS` lookups for one question. When that confirms a name, the reading is settled and the model is
 *     never asked.
 *  3. Otherwise, for a query of three words or more on its first pass, the model is asked to sort the words
 *     (`model.server.ts`), while the search the rules would run is already under way. If the model names entities and
 *     the index confirms every one, its reading replaces the rules'; if not, the rules' search is the answer.
 *  4. With a confirmed institution, researcher or venue the papers come from an OpenAlex list filtered by their ids
 *     (1 credit; 10 when there are also words). When the credit gate refuses, the free ten most cited title matches
 *     stand in (`mode: 'top'`). When OpenAlex fails, the words go to the present search as typed.
 *  5. Without one, the present search runs with the constraints as real filters.
 *
 * So the answer is never worse than `/api/research/search` for the same words: every path that cannot do better
 * ends there.
 */
import { ABSENT_STATUSES, orFallback } from '@/lib/errors/settle';
import type { SearchResponse } from '../../scholar.contract';
import { fieldById } from '../fields';
import { parseQuery } from '../ids';
import { budgetLevel } from '../net/budget.server';
import { SourceError } from '../net/http.server';
import { getResearcher, rowSingle, titlesAutocomplete } from '../openalex.server';
import { candidateToRow, titleCandidate } from '../search/candidate';
import { readRows, writeRow } from '../search/enrich.server';
import { search, type SearchInput } from '../service.server';
import type { SearchSource, TypeFilter } from '../sources';
import type { Researcher, ResearcherSummary, WorkSearchResult, WorkSort, WorkSummary, YearCount } from '../types';
import { facetGroups, fieldsFromGroups, personHits, scopedWorks, yearsFromGroups, type ScopedRow } from './index.server';
import { nameWords, personMatch } from './match';
import { MODEL_MAX_CHARS, MODEL_MIN_WORDS, modelReading, type ModelReading } from './model.server';
import { resolve, type Resolved } from './resolve.server';
import { parseRules, type RuleReading } from './rules';
import type { AppliedFilters, Facets, FilterKey, FindReading, FindResponse, FindType, LabAnswer, LabCoauthor, ModelUse, ReadBy, Understood } from './types';

/** What `resolve` answers: the reading and the clock it was read under. */
type Resolution = Awaited<ReturnType<typeof resolve>>;

export interface FindInput extends Omit<SearchInput, 'type'> {
  type?: FindType | undefined;
  institution?: string | undefined;
  author?: string | undefined;
  venue?: string | undefined;
  drop?: string | undefined;
  interpret?: '0' | '1' | undefined;
}

export interface FindContext {
  /** The caller's rate-limit address, counted only when a model call is really made. */
  address: string;
  now?: Date;
}

export interface FindResult {
  body: FindResponse;
  /** False when the model was wanted but was limited or failed: that answer is one reader's and is not shared. */
  shared: boolean;
}

export const PER_PAGE = 20;
/** A lab's list is fetched 100 at a time: its first five pages and the co-author count come from one request. */
const LAB_SAMPLE = 100;
const TOP_SINGLES = 10;
const TOP_BOX_MS = 2_000;
const MAX_COAUTHORS = 24;

const EMPTY_READING: FindReading = {
  intent: 'papers',
  topic: '',
  people: [],
  institutions: [],
  venue: null,
  field: null,
  years: { from: null, to: null },
  type: null,
  openAccess: false,
  sort: null,
};

const typeFilterOf = (type: FindType | null | undefined): Exclude<TypeFilter, 'any'> | undefined => (type === 'review' ? 'article' : (type ?? undefined));

// ── facets ────────────────────────────────────────────────────────────────

function facetsOfRows(rows: readonly WorkSummary[], years: readonly YearCount[]): Facets {
  const types = new Map<string, number>();
  const fields = new Map<number, { name: string; count: number }>();
  let open = 0;
  for (const r of rows) {
    if (r.type) types.set(r.type, (types.get(r.type) ?? 0) + 1);
    if (r.field) fields.set(r.field.id, { name: r.field.name, count: (fields.get(r.field.id)?.count ?? 0) + 1 });
    if (r.locations.isOpenAccess) open++;
  }
  return {
    years: { scope: 'results', values: [...years] },
    types: { scope: 'results', values: [...types].map(([type, count]) => ({ type, count })).sort((a, b) => b.count - a.count) },
    fields: { scope: 'results', values: [...fields].map(([id, v]) => ({ field: { id, name: v.name }, count: v.count })).sort((a, b) => b.count - a.count) },
    openAccess: rows.length ? { scope: 'results', open, closed: rows.length - open } : null,
    institutions: { scope: 'results', values: [] },
  };
}

function yearsOfRows(rows: readonly WorkSummary[]): YearCount[] {
  const by = new Map<number, number>();
  for (const r of rows) if (r.year) by.set(r.year, (by.get(r.year) ?? 0) + 1);
  return [...by].map(([year, count]) => ({ year, count })).sort((a, b) => a.year - b.year);
}

/**
 * The index's own counts for a filtered list with no words: one `group_by` each for years, types, fields and open
 * access (and institutions, for a researcher with none chosen), 1 credit apiece, kept a day. Only asked while the
 * OpenAlex day is 'normal'; a facet the gate refuses keeps its count over the rows.
 */
async function indexFacets(filter: string, withInstitutions: boolean, fallback: Facets): Promise<Facets> {
  const groups = (group: Parameters<typeof facetGroups>[1]) => orFallback(facetGroups(filter, group), null, { source: 'rmh-research:find-facets', expect: [...ABSENT_STATUSES, 429] });
  const [years, types, fields, oa, institutions] = await Promise.all([
    groups('publication_year'),
    groups('type'),
    groups('primary_topic.field.id'),
    groups('open_access.is_oa'),
    withInstitutions ? groups('authorships.institutions.lineage') : Promise.resolve(null),
  ]);
  const count = (key: string) => oa?.find((g) => g.key === key || g.key.endsWith(`/${key}`))?.count ?? 0;
  return {
    years: years ? { scope: 'index', values: yearsFromGroups(years) } : fallback.years,
    types: types ? { scope: 'index', values: types.slice(0, 12).map((g) => ({ type: g.name, count: g.count })) } : fallback.types,
    fields: fields ? { scope: 'index', values: fieldsFromGroups(fields).slice(0, 12) } : fallback.fields,
    openAccess: oa ? { scope: 'index', open: count('true'), closed: count('false') } : fallback.openAccess,
    institutions: institutions
      ? {
          scope: 'index',
          values: institutions.slice(0, 12).flatMap((g) => {
            const id = /(I\d+)$/.exec(g.key)?.[1];
            return id ? [{ id, name: g.name, count: g.count }] : [];
          }),
        }
      : fallback.institutions,
  };
}

// ── the filtered list ─────────────────────────────────────────────────────

interface Scope {
  resolved: Resolution;
  institution: Resolved['institution'];
  from: number | null;
  to: number | null;
  type: FindType | null;
  oa: boolean;
  field: number | null;
  sort: WorkSort;
}

const OA_TYPE: Record<FindType, string | null> = {
  article: 'type:article',
  review: 'type:review',
  preprint: 'type:preprint',
  book: 'type:book|book-chapter',
  dataset: 'type:dataset',
  software: null,
};

/** OpenAlex's `filter=` for a scope. Ids are validated upstream (`I…`, `A…`, `S…`), the rest are numbers. */
export function scopeFilter(s: Scope): string {
  const parts: string[] = [];
  if (s.resolved.person) parts.push(`author.id:${s.resolved.person.id}`);
  // A second `author.id` is an AND: the papers both wrote.
  if (s.resolved.also) parts.push(`author.id:${s.resolved.also.id}`);
  if (s.institution) parts.push(`authorships.institutions.lineage:${s.institution.id}`);
  if (s.resolved.venue) parts.push(`primary_location.source.id:${s.resolved.venue.id}`);
  if (s.from && s.to) parts.push(`publication_year:${s.from}-${s.to}`);
  else if (s.from) parts.push(`publication_year:>${s.from - 1}`);
  else if (s.to) parts.push(`publication_year:<${s.to + 1}`);
  const type = s.type ? OA_TYPE[s.type] : null;
  if (type) parts.push(type);
  if (s.oa) parts.push('is_oa:true');
  if (s.field) parts.push(`primary_topic.field.id:${s.field}`);
  return parts.join(',');
}

/**
 * The people who publish with the head from the same place, most shared papers first. With an institution, those
 * whose byline on a paper names it (or a part of it). Without one, those whose byline on a paper shares an
 * institution with the head's own byline on that paper. Co-authorship at an institution, never lab membership.
 */
export function coauthorsOf(rows: readonly ScopedRow[], headId: string, institutionId: string | null): LabCoauthor[] {
  const by = new Map<string, LabCoauthor>();
  for (const { row, bylines } of rows) {
    const heads = new Set(bylines.filter((b) => b.id === headId).flatMap((b) => b.institutions));
    for (const b of bylines) {
      if (b.id === headId) continue;
      const together = institutionId ? b.institutions.includes(institutionId) : b.institutions.some((i) => heads.has(i));
      if (!together) continue;
      const have = by.get(b.id);
      if (have) {
        have.papers++;
        if (row.year && (have.lastYear == null || row.year > have.lastYear)) have.lastYear = row.year;
      } else by.set(b.id, { id: b.id, name: b.name, orcid: b.orcid, papers: 1, lastYear: row.year });
    }
  }
  return [...by.values()].sort((a, b) => b.papers - a.papers || (b.lastYear ?? 0) - (a.lastYear ?? 0) || a.name.localeCompare(b.name)).slice(0, MAX_COAUTHORS);
}

/** The free stand-in for a list the gate refused: the ten most cited works whose title matches, with full rows where free. */
async function topTen(topic: string, filter: string): Promise<WorkSummary[]> {
  const hits = await titlesAutocomplete(topic, filter);
  const ids = hits.map((h) => h.id);
  const kept = await readRows(ids);
  const fetched = new Map<string, WorkSummary>();
  const missing = ids.filter((id) => !kept.has(id)).slice(0, TOP_SINGLES);
  if (missing.length) {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const singles = Promise.all(
      missing.map((id) =>
        rowSingle(id).then(
          (row) => {
            writeRow(id, row);
            if (row) fetched.set(id, row);
          },
          () => undefined,
        ),
      ),
    );
    await Promise.race([singles, new Promise<void>((done) => (timer = setTimeout(done, TOP_BOX_MS)))]);
    if (timer) clearTimeout(timer);
  }
  return hits.map((h, i) => kept.get(h.id) ?? fetched.get(h.id) ?? candidateToRow(titleCandidate(h, i + 1, 'other')));
}

interface ScopedAnswer {
  mode: 'index' | 'top';
  search: WorkSearchResult;
  lab: LabAnswer | null;
  facets: Facets;
  head: Researcher | null;
}

async function scopedAnswer(scope: Scope, input: FindInput): Promise<ScopedAnswer> {
  const { resolved } = scope;
  const page = input.page ?? 1;
  const topic = resolved.topic;
  const filter = scopeFilter(scope);
  const isLab = resolved.person?.role === 'head';
  const head = resolved.person ? (resolved.person.record ?? (await getResearcher(resolved.person.id))) : null;
  const budget = await budgetLevel();
  const base = {
    kind: 'works' as const,
    source: 'openalex' as const,
    page,
    perPage: PER_PAGE,
    sortApplied: scope.sort,
    typeApplied: typeFilterOf(scope.type) ?? ('any' as const),
    pending: [],
    pass: input.pass ?? 0,
    notices: [],
    level: budget.level,
  };
  const labOf = (rows: readonly ScopedRow[], total: number): LabAnswer | null =>
    isLab && head
      ? {
          head,
          institution: scope.institution?.ref ?? null,
          counted: scope.institution ? 'institution' : 'shared-affiliation',
          coauthors: coauthorsOf(rows, head.id, scope.institution?.id ?? null),
          basis: { papers: rows.length, total, sort: scope.sort },
        }
      : null;

  try {
    // A lab's first hundred papers come in one request: they are its first five pages and the co-author count.
    const sampled = isLab && page * PER_PAGE <= LAB_SAMPLE;
    const list = await scopedWorks({
      filter,
      search: topic || undefined,
      sort: scope.sort,
      page: sampled ? 1 : page,
      perPage: sampled ? LAB_SAMPLE : PER_PAGE,
    });
    const shown = sampled ? list.rows.slice(PER_PAGE * (page - 1), PER_PAGE * page) : list.rows;
    const rows = shown.map((r) => r.row);
    const rowFacets = facetsOfRows(rows, yearsOfRows(rows));
    const facets = !topic && budget.level === 'normal' && list.total > rows.length ? await indexFacets(filter, !!resolved.person && !scope.institution, rowFacets) : rowFacets;
    return {
      mode: 'index',
      head,
      lab: labOf(sampled ? list.rows : [], list.total),
      facets,
      search: {
        ...base,
        total: list.total,
        exactTotal: true,
        hasMore: PER_PAGE * page < list.total,
        results: rows,
        years: facets.years.values,
        yearsScope: facets.years.scope,
        sources: [{ source: 'openalex', state: rows.length ? 'ok' : 'empty', total: list.total, reason: 'chosen' }],
        until: null,
      },
    };
  } catch (err) {
    if (!(err instanceof SourceError && err.source === 'openalex' && err.kind === 'budget')) throw err;
    const rows = page === 1 ? await topTen(topic, filter) : [];
    const until = err.until ?? budget.until;
    return {
      mode: 'top',
      head,
      lab: labOf([], 0),
      facets: facetsOfRows(rows, yearsOfRows(rows)),
      search: {
        ...base,
        total: rows.length,
        exactTotal: false,
        hasMore: false,
        results: rows,
        years: yearsOfRows(rows),
        yearsScope: 'results',
        sources: [{ source: 'openalex', state: 'skipped', skip: 'allowance', total: null, reason: 'chosen' }],
        until: until ? new Date(until).toISOString() : null,
      },
    };
  }
}

// ── what was understood ───────────────────────────────────────────────────

const yearsValue = (from: number | null, to: number | null) => (from != null && to != null ? (from === to ? String(from) : `${from}-${to}`) : from != null ? `${from}-` : `-${to}`);

function summaryOf(r: Researcher): ResearcherSummary {
  return { id: r.id, name: r.name, orcid: r.orcid, institution: r.institution, works: r.works, citations: r.citations, h: r.h, fields: r.fields, topTopics: r.topTopics };
}

/** Researchers whose name is exactly the words of a short query, for a page that wants to offer them beside the papers. */
async function namesake(topic: string): Promise<ResearcherSummary[]> {
  const words = topic.split(/\s+/).filter(Boolean);
  if (words.length < 2 || words.length > 4 || /\d/.test(topic)) return [];
  const hits = await personHits(topic, null);
  const typed = nameWords(topic);
  return hits
    // A one-paper profile whose name has more words than the reader typed is a stray, not a namesake.
    .filter((h) => personMatch(topic, h.name) && (h.works > 1 || nameWords(h.name).length <= typed.length))
    .sort((a, b) => b.works - a.works)
    .slice(0, 3)
    .map((h) => ({ id: h.id, name: h.name, orcid: null, institution: null, works: h.works, citations: h.citations, h: null, fields: [], topTopics: [] }));
}

function dropSet(raw: string | undefined): Set<FilterKey> {
  return new Set((raw ?? '').split(',').filter(Boolean) as FilterKey[]);
}

/** The answer when nothing is interpreted: the present search, wrapped. */
async function passThrough(input: FindInput, mode: 'identifier' | 'keyword'): Promise<FindResult> {
  const found = await search({ ...input, type: typeFilterOf(input.type) });
  const rows = found.kind === 'works' ? found.results : [];
  return {
    shared: true,
    body: {
      mode,
      reading: { ...EMPTY_READING, topic: mode === 'identifier' ? '' : input.q },
      readBy: 'none',
      model: 'not-needed',
      understood: [],
      unmatched: [],
      suggestions: [],
      filters: {
        q: mode === 'identifier' ? '' : input.q,
        institution: null,
        author: null,
        venue: null,
        field: fieldById(input.field) ? { id: input.field as number, name: fieldById(input.field)?.name ?? '' } : null,
        from: input.from ?? null,
        to: input.to ?? null,
        type: typeFilterOf(input.type) ?? 'any',
        oa: input.oa === '1',
        sort: found.kind === 'works' ? found.sortApplied : 'relevance',
        source: found.kind === 'works' ? found.source : 'openalex',
        inferred: [],
      },
      people: [],
      lab: null,
      search: found,
      facets: facetsOfRows(rows, found.kind === 'works' ? found.years : []),
    },
  };
}

interface Plan {
  resolved: Resolution;
  readBy: ReadBy;
  model: ModelUse;
}

/**
 * Whether the model is worth asking: never for a settled reading or a short or long query. A later page, a later
 * pass and a reader's own pick ask too, so the question keeps the reading its first page had: that reading is kept
 * for 30 days, so asking again costs no call, and a call that is made is counted against the same limits.
 */
function modelEligible(input: FindInput, rules: RuleReading, settled: Resolved): boolean {
  if (rules.literal || input.interpret === '0') return false;
  if (settled.found) return false;
  // A lab's words were already split against the index: the model has no other names to offer for them. A bare
  // "group" or "team" that named nobody was not a lab.
  if ((rules.lab && !rules.lab.weak) || (rules.person?.head && rules.person.strong)) return false;
  if (rules.words < MODEL_MIN_WORDS || input.q.length > MODEL_MAX_CHARS) return false;
  return settled.topic.split(/\s+/).filter(Boolean).length >= 2;
}

function keywordInput(input: FindInput, r: Resolved, usable: boolean): { search: SearchInput; applied: { from: number | null; to: number | null; type: FindType | null; oa: boolean; field: number | null; sort: WorkSort }; q: string; review: boolean } {
  const reading = r.reading;
  // With no words left to search, the constraints have nothing to filter: the query goes as typed.
  const from = input.from ?? (usable ? reading.years.from : null) ?? null;
  const to = input.to ?? (usable ? reading.years.to : null) ?? null;
  const readType = usable ? reading.type : null;
  const type = input.type ?? readType;
  const oa = input.oa === '1' || (usable && reading.openAccess);
  const field = input.field ?? (usable ? reading.field : null) ?? null;
  const sort = input.sort ?? (usable ? reading.sort : null) ?? 'relevance';
  // The joined list cannot filter on reviews: the word stays in the search.
  const words = usable ? r.topic : input.q;
  const review = type === 'review';
  const q = review && !/\breviews?\b/i.test(words) ? `${words} review` : words;
  return {
    q,
    review,
    applied: { from, to, type: type === 'review' ? null : type, oa, field, sort },
    search: {
      q,
      source: input.source,
      type: type === 'review' ? undefined : (type ?? undefined),
      pass: input.pass,
      page: input.page,
      from: from ?? undefined,
      to: to ?? undefined,
      oa: oa ? '1' : undefined,
      sort,
      field: field ?? undefined,
    },
  };
}

/**
 * Answer a query. Throws `SourceError` only where the present search would (every index it asked failed with
 * nothing kept).
 */
export async function find(input: FindInput, ctx: FindContext): Promise<FindResult> {
  const now = ctx.now ?? new Date();
  if (parseQuery(input.q).kind !== 'text') return passThrough(input, 'identifier');
  if (input.kind === 'authors') return passThrough(input, 'keyword');

  const drop = dropSet(input.drop);
  const explicit = { institution: input.institution, author: input.author, venue: input.venue };
  const rules = input.interpret === '0' ? { ...parseRules('', now), literal: true } : parseRules(input.q, now);
  const literal = rules.literal;

  // ── read ─────────────────────────────────────────────────────────────────
  let plan: Plan;
  let keywordAhead: Promise<SearchResponse> | null = null;
  try {
    const byRules = await resolve({ q: input.q, rules, model: null, explicit, drop, now });
    plan = { resolved: byRules, readBy: literal ? 'none' : 'rules', model: 'not-needed' };
    // Names that could not be settled in time are not asked again of the model: the answer is by the words.
    if (!byRules.late && modelEligible(input, rules, byRules)) {
      // The rules' search starts now, so asking the model costs the reader no extra wait when it changes nothing.
      const ahead = keywordInput(input, byRules, byRules.topic.length > 0).search;
      keywordAhead = search(ahead);
      // Awaited below, where a failure is handled; this only keeps an early rejection from going unhandled.
      void orFallback(keywordAhead, undefined, { source: 'rmh-research:find-ahead', expect: [...ABSENT_STATUSES, 429] });
      const outcome = await modelReading(input.q, ctx.address, now);
      if (outcome.status === 'ok') {
        const byModel = await resolve({ q: input.q, rules, model: outcome.reading as ModelReading, explicit, drop, now });
        if (byModel.usedModel) plan = { resolved: byModel, readBy: 'model', model: 'used' };
        else plan = { resolved: byModel, readBy: 'rules', model: byModel.modelUnconfirmed ? 'unconfirmed' : 'not-needed' };
      } else plan.model = outcome.status;
    }
  } catch (err) {
    // The index that confirms names did not answer: nothing can be confirmed, so the words are searched as typed.
    if (!(err instanceof SourceError)) throw err;
    const out = await passThrough({ ...input, type: input.type === 'review' ? undefined : input.type }, 'keyword');
    return { ...out, shared: false };
  }

  const { resolved } = plan;
  const reading = resolved.reading;
  const understood: Understood[] = [...resolved.recognised];
  const inferred: FilterKey[] = [];
  const shared = plan.model !== 'limited' && plan.model !== 'failed';
  const note = (kind: Understood['kind'], key: FilterKey, value: string, id: string | null, text: string | null, status: Understood['status'] = 'applied', from: Understood['from'] = 'query') => {
    understood.push({ kind, status, text, value, id, from });
    if (from !== 'param' && status === 'applied') inferred.push(key);
  };
  for (const u of resolved.unmatched) understood.push({ kind: u.kind, status: u.reason === 'none' ? 'unmatched' : 'ambiguous', text: u.text, value: u.text, id: null, from: 'query' });

  const scoped = !!(resolved.institution || resolved.person || resolved.venue);
  let body: FindResponse;

  if (scoped) {
    // ── an OpenAlex list filtered by the confirmed entities ─────────────────
    const head = resolved.person ? (resolved.person.record ?? (await orFallback(getResearcher(resolved.person.id), null, { source: 'rmh-research:find-head' }))) : null;
    if (resolved.person) resolved.person.record = head;
    const institution = resolved.institution;
    const type = input.type ?? reading.type;
    const scope: Scope = {
      resolved,
      institution,
      from: input.from ?? reading.years.from,
      to: input.to ?? reading.years.to,
      type,
      oa: input.oa === '1' || reading.openAccess,
      field: input.field ?? reading.field,
      sort: input.sort ?? reading.sort ?? (resolved.topic ? 'relevance' : resolved.person?.role === 'head' ? 'newest' : 'cited'),
    };
    if (!resolved.topic && scope.sort === 'relevance') scope.sort = 'cited';
    let answer: ScopedAnswer | null = null;
    try {
      answer = await scopedAnswer(scope, input);
    } catch (err) {
      if (!(err instanceof SourceError)) throw err;
    }
    if (!answer) {
      // OpenAlex failed: the present search still answers the words.
      const out = await passThrough({ ...input, type: input.type === 'review' ? undefined : input.type }, 'keyword');
      return { shared: false, body: { ...out.body, model: plan.model, unmatched: resolved.unmatched, understood: understood.map((u) => (u.status === 'applied' ? { ...u, status: 'recognised' as const } : u)) } };
    }
    if (institution) note('institution', 'institution', institution.name, institution.id, institution.text, 'applied', institution.from);
    if (resolved.person) understood.push({ kind: 'person', status: 'applied', text: resolved.person.text, value: head?.name ?? resolved.person.name, id: resolved.person.id, role: resolved.person.role, from: resolved.person.from });
    if (resolved.person && resolved.person.from !== 'param') inferred.push('person');
    const also = resolved.also;
    if (also) understood.push({ kind: 'person', status: 'applied', text: also.text, value: also.name, id: also.id, role: 'coauthor', from: also.from });
    if (also && also.from !== 'param') inferred.push('coauthor');
    if (resolved.venue) note('venue', 'venue', resolved.venue.name, resolved.venue.id, resolved.venue.text, 'applied', resolved.venue.from);
    const fieldRef = fieldById(scope.field);
    if (fieldRef) note('field', 'field', fieldRef.name, String(fieldRef.id), null, 'applied', input.field ? 'param' : 'query');
    if (scope.from != null || scope.to != null) note('years', 'years', yearsValue(scope.from, scope.to), null, null, 'applied', input.from || input.to ? 'param' : 'query');
    const typeApplied = type && OA_TYPE[type] ? type : null;
    if (type) note('type', 'type', type, null, null, typeApplied ? 'applied' : 'keyword', input.type ? 'param' : 'query');
    if (scope.oa) note('oa', 'oa', '1', null, null, 'applied', input.oa ? 'param' : 'query');
    if (input.sort || reading.sort) note('sort', 'sort', scope.sort, null, null, 'applied', input.sort ? 'param' : 'query');
    if (resolved.topic) understood.push({ kind: 'topic', status: 'applied', text: resolved.topic, value: resolved.topic, id: null, from: 'query' });
    const filters: AppliedFilters = {
      q: resolved.topic,
      institution: institution?.ref ?? null,
      author: resolved.person ? { id: resolved.person.id, name: head?.name ?? resolved.person.name } : null,
      ...(also ? { coauthor: { id: also.id, name: also.name } } : {}),
      venue: resolved.venue ? { id: resolved.venue.id, name: resolved.venue.name } : null,
      field: fieldRef ? { id: fieldRef.id, name: fieldRef.name } : null,
      from: scope.from,
      to: scope.to,
      type: typeApplied ?? 'any',
      oa: scope.oa,
      sort: scope.sort,
      source: 'openalex',
      inferred,
    };
    body = {
      mode: answer.mode,
      reading,
      readBy: plan.readBy,
      model: plan.model,
      understood,
      unmatched: resolved.unmatched,
      suggestions: [],
      filters,
      people: head ? [summaryOf(head)] : [],
      lab: answer.lab,
      search: { ...answer.search, resolved: null },
      facets: answer.facets,
    };
    return { body, shared };
  }

  // ── the present search, with the constraints as filters ───────────────────
  const usable = !literal && resolved.topic.length > 0;
  const kw = keywordInput(input, resolved, usable);
  const sameAsAhead = keywordAhead && plan.readBy !== 'model';
  const [found, people] = await Promise.all([
    sameAsAhead ? (keywordAhead as Promise<SearchResponse>) : search(kw.search),
    usable && (input.page ?? 1) === 1 ? orFallback(resolved.within(namesake(resolved.topic)).then((p) => p ?? []), [], { source: 'rmh-research:find-namesake' }) : Promise.resolve([]),
  ]);
  const a = kw.applied;
  const fieldRef = fieldById(a.field);
  if (fieldRef) note('field', 'field', fieldRef.name, String(fieldRef.id), null, 'applied', input.field ? 'param' : 'query');
  if (a.from != null || a.to != null) note('years', 'years', yearsValue(a.from, a.to), null, null, 'applied', input.from || input.to ? 'param' : 'query');
  if (kw.review) note('type', 'type', 'review', null, null, 'keyword', input.type ? 'param' : 'query');
  else if (a.type) note('type', 'type', a.type, null, null, 'applied', input.type ? 'param' : 'query');
  if (a.oa) note('oa', 'oa', '1', null, null, 'applied', input.oa ? 'param' : 'query');
  if (input.sort || (usable && reading.sort)) note('sort', 'sort', a.sort, null, null, 'applied', input.sort ? 'param' : 'query');
  if (usable && understood.length) understood.push({ kind: 'topic', status: 'applied', text: resolved.topic, value: resolved.topic, id: null, from: 'query' });
  const rows = found.kind === 'works' ? found.results : [];
  body = {
    mode: 'keyword',
    reading: usable ? reading : { ...EMPTY_READING, topic: input.q },
    readBy: usable ? plan.readBy : 'none',
    model: plan.model,
    understood,
    unmatched: resolved.unmatched,
    suggestions: resolved.suggestions,
    filters: {
      q: kw.q,
      institution: null,
      author: null,
      venue: null,
      field: fieldRef ? { id: fieldRef.id, name: fieldRef.name } : null,
      from: a.from,
      to: a.to,
      type: found.kind === 'works' && found.typeApplied !== 'any' ? found.typeApplied : 'any',
      oa: a.oa,
      sort: found.kind === 'works' ? found.sortApplied : a.sort,
      source: (found.kind === 'works' ? found.source : 'openalex') as SearchSource,
      inferred,
    },
    people,
    lab: null,
    search: found,
    facets: facetsOfRows(rows, found.kind === 'works' ? found.years : []),
  };
  return { body, shared };
}
