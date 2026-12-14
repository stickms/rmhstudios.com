/**
 * One index on its own, when the reader picks it: that index's own order and count, with duplicates inside the list
 * joined and rows enriched with OpenAlex where the row cache or a batch has them. No re-ranking.
 *
 * Every index goes through the same fills and passes as the joined list, so a slow index (Europe PMC, arXiv) answers
 * `pending` first and lands on a later pass. OpenAlex search costs 10 credits a page in the capped `search` lane; when
 * the lane is closed the joined list answers instead, with notice `openalex-search-resting`.
 */
import { arxivSearch } from '../clients/arxiv.server';
import { crossrefSearch } from '../clients/crossref.server';
import { dataciteSearch } from '../clients/datacite.server';
import { EUROPEPMC_PAGE_CAP, europepmcSearch } from '../clients/europepmc.server';
import { budgetLevel } from '../net/budget.server';
import { fillSource, PASS_DEADLINE_MS, sourceCacheKey, type Fill } from '../net/fills.server';
import { SourceError } from '../net/http.server';
import { searchWorksOpenAlex } from '../openalex.server';
import { pubmedSearch } from '../pubmed.server';
import { sortFor, typeFor, type IndexId, type TypeFilter } from '../sources';
import type { SearchNotice, WorkSearchResult, WorkSort, WorkSummary } from '../types';
import type { Candidate, SourcePage } from './candidate';
import { enrich } from './enrich.server';
import { yearsOf, runState, searchJoined, PER_PAGE } from './joined.server';
import { cluster, pickPrimary } from './merge';
import { parseQueryTerms, queryKey } from './query';

export interface OneIndexInput {
  q: string;
  page: number;
  sort: WorkSort;
  type: TypeFilter;
  field: number | null;
  from: number | null;
  to: number | null;
  oa: boolean;
  pass: number;
}

/** OpenAlex search's page, as a fill value (rows, not candidates). */
interface OpenAlexPage {
  total: number;
  rows: WorkSummary[];
}

const TIMEOUT_MS: Record<IndexId, number> = {
  openalex: 8_000,
  crossref: 8_000,
  pubmed: 8_000,
  datacite: 8_000,
  europepmc: 30_000,
  arxiv: 25_000,
};
const ENRICH_BOX_MS = 2_000;
/**
 * The last pass's wait for the slow indexes. Their fills may run 30 s (Europe PMC) or 25 s (arXiv), and the first
 * three passes wait 16.5 s in all, so a last pass of 14 s outlasts the fill: the page never says "did not answer in
 * time" a moment before the answer lands.
 */
const SLOW_LAST_PASS_MS = 14_000;
const SLOW: ReadonlySet<IndexId> = new Set(['europepmc', 'arxiv']);

function ttlSec(source: IndexId, sort: WorkSort, empty: boolean): number {
  if (empty || sort === 'newest') return 3_600;
  return source === 'arxiv' ? 43_200 : 21_600;
}

function candidatePage(source: Exclude<IndexId, 'openalex'>, input: OneIndexInput, sort: WorkSort, type: TypeFilter): (signal: AbortSignal) => Promise<SourcePage> {
  const { q, page, from, to, oa } = input;
  const offset = PER_PAGE * (page - 1);
  const parsed = parseQueryTerms(q);
  switch (source) {
    case 'crossref':
      return (signal) => crossrefSearch({ q, offset, rows: PER_PAGE, sort, from, to, type, today: new Date().toISOString().slice(0, 10) }, signal);
    case 'pubmed':
      return (signal) =>
        pubmedSearch({ q, retstart: offset, retmax: PER_PAGE, sort: sort === 'newest' ? 'newest' : 'relevance', from, to, type, oaOnly: oa }, signal);
    case 'europepmc':
      return (signal) => europepmcSearch({ q, page, sort, from, to, type, oaOnly: oa }, signal);
    case 'arxiv':
      return (signal) => arxivSearch({ terms: parsed.terms, phrases: parsed.phrases, start: offset, sort: sort === 'newest' ? 'newest' : 'relevance', from, to }, signal);
    case 'datacite':
      return (signal) => dataciteSearch({ terms: parsed.terms, page, size: PER_PAGE, sort, type, from, to }, signal);
  }
}

async function waitFor(fill: Fill<unknown>, deadline: number): Promise<void> {
  const left = Math.max(50, deadline - Date.now());
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    fill.settled,
    new Promise<void>((resolve) => {
      timer = setTimeout(resolve, left);
    }),
  ]);
  if (timer) clearTimeout(timer);
}

/** Rows in the index's order: duplicates inside the list joined, each enriched where OpenAlex knows it. */
async function rowsOf(cands: readonly Candidate[]): Promise<{ rows: WorkSummary[]; limited: boolean }> {
  const enriched = await enrich(cands, { level: 'normal', timeBoxMs: ENRICH_BOX_MS });
  const clusters = cluster(cands, enriched.rows);
  const firstRank = (c: { members: Candidate[] }) => Math.min(...c.members.map((m) => m.rank));
  const rows = clusters
    .sort((a, b) => firstRank(a) - firstRank(b))
    .map((c) => pickPrimary(c, enriched.rows))
    .filter((r) => r.id);
  return { rows, limited: enriched.limited };
}

/** A search of one index, chosen by the reader. */
export async function searchOne(source: IndexId, input: OneIndexInput, now = new Date()): Promise<WorkSearchResult> {
  const pass = Math.max(0, Math.min(3, input.pass));
  const wait = pass === 3 && SLOW.has(source) ? SLOW_LAST_PASS_MS : PASS_DEADLINE_MS[pass]!;
  const deadline = Date.now() + wait;
  const sort = sortFor(source, input.sort);
  const type = typeFor(source, input.type);
  const budget = await budgetLevel();
  const qKey = queryKey(input.q);
  const sliceQuery = { q: qKey, page: input.page, sort, type, from: input.from, to: input.to, oa: input.oa, field: source === 'openalex' ? input.field : null };
  const key = sourceCacheKey(source, sliceQuery);
  const notices: SearchNotice[] = [];

  let total = 0;
  let rows: WorkSummary[] = [];
  let state: ReturnType<typeof runState>;

  if (source === 'openalex') {
    const fill = fillSource<OpenAlexPage>(
      key,
      (v) => ttlSec(source, sort, v.rows.length === 0),
      TIMEOUT_MS.openalex,
      (signal) =>
        searchWorksOpenAlex(
          { q: input.q, page: input.page, sort, filter: { from: input.from, to: input.to, oa: input.oa, field: input.field, type } },
          signal,
        ),
    );
    await waitFor(fill, deadline);
    const value = fill.state() === 'pending' ? null : await fill.settled;
    const err = fill.error();
    if (err instanceof SourceError && err.kind === 'budget') {
      // The search lane is closed: the joined list answers, and the page says why and until when.
      const joined = await searchJoined(input, now);
      const until = err.until ?? budget.until;
      return {
        ...joined,
        notices: [...joined.notices, 'openalex-search-resting'],
        until: until ? new Date(until).toISOString() : joined.until,
      };
    }
    state = runState(fill, !!value?.rows.length, pass === 3);
    if (state.state === 'error' || state.state === 'skipped') throw err instanceof SourceError ? err : new SourceError('openalex', 0, 'down');
    if (value) {
      total = value.total;
      rows = value.rows;
    }
  } else {
    const fill = fillSource<SourcePage>(key, (v) => ttlSec(source, sort, v.candidates.length === 0), TIMEOUT_MS[source], candidatePage(source, input, sort, type));
    await waitFor(fill, deadline);
    const value = fill.state() === 'pending' ? null : await fill.settled;
    state = runState(fill, !!value?.candidates.length, pass === 3);
    const err = fill.error();
    if (state.state === 'error' && err instanceof SourceError && err.kind === 'bad-request') {
      // The index refused the query's syntax: say so, rather than that the index did not answer.
      notices.push('query-not-understood');
      state = { state: 'empty' };
    } else if (state.state === 'error' || state.state === 'skipped') {
      throw err instanceof SourceError ? err : new SourceError(source, 0, 'down');
    }
    if (value) {
      total = value.total ?? value.candidates.length;
      const built = await rowsOf(value.candidates);
      rows = built.rows;
    }
  }

  if (budget.level === 'resting') notices.push('openalex-resting');
  const pending = state.state === 'pending' ? [source] : [];
  const pageCap = source === 'europepmc' ? EUROPEPMC_PAGE_CAP : Infinity;
  const hasMore = input.page < pageCap && PER_PAGE * input.page < total;
  return {
    kind: 'works',
    source,
    total,
    exactTotal: source !== 'crossref',
    page: input.page,
    perPage: PER_PAGE,
    hasMore,
    results: rows,
    years: source === 'openalex' ? yearsOf(rows) : [],
    yearsScope: 'results',
    sortApplied: sort,
    typeApplied: type,
    sources: [{ source, state: state.state, ...(state.skip ? { skip: state.skip } : {}), total: total || null, reason: 'chosen' }],
    pending,
    pass,
    notices,
    level: budget.level,
    until: notices.length && budget.until ? new Date(budget.until).toISOString() : null,
  };
}
