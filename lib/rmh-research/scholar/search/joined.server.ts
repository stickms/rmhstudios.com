/**
 * The joined search: one list from Crossref, OpenAlex's free title matches, PubMed, DataCite and (in the background)
 * arXiv, enriched with OpenAlex rows, merged into one row per paper and ranked in one explainable order.
 *
 * Each index's slice is cached on its own and fetched by a fill that outlives the request (`fills.server.ts`), so the
 * list is rebuilt from those caches on every request. A request waits for its sources until its pass deadline, then
 * answers with what has arrived and names the rest in `pending`; the page asks the next pass until nothing is pending.
 *
 * Batches: batch `d` asks each index for its next slice. Each batch is enriched, merged, filtered and ranked on its
 * own and appended after the rows earlier batches placed, so earlier rows never move when a later batch lands.
 */
import { peekL1, putL1 } from '@/lib/cached.server';
import { redisGetJSON, redisSetJSON } from '@/lib/redis.server';
import { arxivSearch } from '../clients/arxiv.server';
import { crossrefSearch } from '../clients/crossref.server';
import { dataciteSearch } from '../clients/datacite.server';
import { budgetLevel } from '../net/budget.server';
import { fillSource, PASS_DEADLINE_MS, sourceCacheKey, type Fill } from '../net/fills.server';
import { SourceError } from '../net/http.server';
import { oaWorkFilter, titlesAutocomplete } from '../openalex.server';
import { pubmedSearch } from '../pubmed.server';
import type { IndexId, TypeFilter } from '../sources';
import type { SearchNotice, SourceRun, SourceRunState, WorkSearchResult, WorkSort, WorkSummary, YearCount } from '../types';
import { titleCandidate, type Candidate, type SourcePage } from './candidate';
import { enrich } from './enrich.server';
import { cluster, pickPrimary, rowKeys, type Cluster } from './merge';
import { memoFrom, memoWantsArxiv, planSources, type PlannedSource, type RouteMemo } from './plan';
import { parseQueryTerms, queryKey, type ParsedQuery } from './query';
import { order, passesFloor, postFilter, scoreAll, wholeQueryOf, type PostFilter, type RankContext, type Scored } from './rank';

export const PER_PAGE = 20;
/** Batches 0 to 3; a list deeper than four batches ends with notice `depth-limit`. */
export const MAX_BATCHES = 4;

type Planned = IndexId | 'openalex-titles';

/** Rows each index returns per batch. */
const SLICE: Record<Planned, number> = { crossref: 40, pubmed: 30, datacite: 25, arxiv: 20, 'openalex-titles': 10, openalex: 0, europepmc: 0 };
/** How long a fill may run: inline sources answer within a pass, arXiv lands in the background. */
const FILL_TIMEOUT_MS: Record<Planned, number> = {
  'openalex-titles': 4_000,
  crossref: 8_000,
  pubmed: 8_000,
  datacite: 8_000,
  arxiv: 25_000,
  openalex: 8_000,
  europepmc: 30_000,
};
const ENRICH_BOX_MS = 2_000;
/**
 * Paid enrichment batches one request may start. Batch 0 usually needs one to three; a deep page that walks every
 * batch then keeps to the row cache and free singles, so a stream of deep pages cannot spend the enrich lane alone.
 */
export const PAID_BATCHES_PER_REQUEST = 3;
/** The deepest joined page: four batches seldom fill more, and a deeper one would only walk every batch for nothing. */
export const MAX_JOINED_PAGE = 10;
const MEMO_TTL_MS = 7 * 24 * 3_600_000;

export interface JoinedInput {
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

/** How long a source's slice stays cached: 6 h, 12 h for arXiv, 1 h for newest and for an empty answer. */
export function sliceTtlSec(source: Planned, sort: WorkSort, page: SourcePage): number {
  if (page.candidates.length === 0 || sort === 'newest') return 3_600;
  return source === 'arxiv' ? 43_200 : 21_600;
}

interface SliceRequest {
  source: Planned;
  key: string;
  run: (signal: AbortSignal) => Promise<SourcePage>;
}

interface Ctx {
  input: JoinedInput;
  parsed: ParsedQuery;
  qKey: string;
  today: string;
  /** The index sort: the joined list's "most cited" reuses the relevance pool. */
  srcSort: 'relevance' | 'newest';
}

/** The request for one index's slice of batch `d`: its cache key holds only what that index uses. */
export function sliceRequest(source: Planned, d: number, ctx: Ctx): SliceRequest | null {
  const { input, parsed, qKey, srcSort } = ctx;
  const { from, to, type, oa } = input;
  switch (source) {
    case 'crossref':
      return {
        source,
        key: sourceCacheKey(source, { q: qKey, batch: d, sort: srcSort, from, to, type }),
        run: (signal) => crossrefSearch({ q: input.q, offset: SLICE.crossref * d, rows: SLICE.crossref, sort: srcSort, from, to, type, today: ctx.today }, signal),
      };
    case 'pubmed':
      return {
        source,
        key: sourceCacheKey(source, { q: qKey, batch: d, sort: srcSort, from, to, type, oa }),
        run: (signal) =>
          pubmedSearch({ q: input.q, retstart: SLICE.pubmed * d, retmax: SLICE.pubmed, sort: srcSort, from, to, type, oaOnly: oa }, signal),
      };
    case 'datacite':
      if (parsed.terms.length === 0) return null;
      return {
        source,
        key: sourceCacheKey(source, { q: qKey, batch: d, sort: srcSort, from, to, type }),
        run: (signal) => dataciteSearch({ terms: parsed.terms, page: d + 1, size: SLICE.datacite, sort: srcSort, type, from, to }, signal),
      };
    case 'arxiv':
      if (parsed.terms.length === 0 && parsed.phrases.length === 0) return null;
      return {
        source,
        key: sourceCacheKey(source, { q: qKey, batch: d, sort: srcSort, from, to }),
        run: (signal) => arxivSearch({ terms: parsed.terms, phrases: parsed.phrases, start: SLICE.arxiv * d, sort: srcSort, from, to }, signal),
      };
    case 'openalex-titles': {
      const filter = oaWorkFilter({ from, to, oa, field: input.field, type });
      const kind = type === 'any' ? 'other' : type;
      return {
        source,
        key: sourceCacheKey(source, { q: qKey, filter }),
        run: async (signal) => {
          const hits = await titlesAutocomplete(input.q, filter || null, signal);
          return { source, total: null, candidates: hits.map((h, i) => titleCandidate(h, i + 1, kind)) };
        },
      };
    }
    default:
      return null;
  }
}

interface Running {
  planned: PlannedSource;
  req: SliceRequest;
  fill: Fill<SourcePage>;
}

function startFills(plan: readonly PlannedSource[], d: number, ctx: Ctx): Running[] {
  const out: Running[] = [];
  for (const planned of plan) {
    const req = sliceRequest(planned.source, d, ctx);
    if (!req) continue;
    const fill = fillSource<SourcePage>(
      req.key,
      (page) => sliceTtlSec(planned.source, ctx.input.sort, page),
      FILL_TIMEOUT_MS[planned.source],
      req.run,
    );
    out.push({ planned, req, fill });
  }
  return out;
}

/** Wait until every fill settled or the deadline passed. */
async function waitFor(fills: readonly Running[], deadline: number): Promise<void> {
  // Even past the deadline, give cached slices the few milliseconds a cache read takes.
  const left = Math.max(50, deadline - Date.now());
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    Promise.all(fills.map((f) => f.fill.settled)),
    new Promise<void>((resolve) => {
      timer = setTimeout(resolve, left);
    }),
  ]);
  if (timer) clearTimeout(timer);
}

/** What a settled (or unsettled) fill means for the reader, as a source run. */
export function runState(fill: Fill<unknown>, hasRows: boolean, lastPass: boolean): { state: SourceRunState; skip?: SourceRun['skip'] } {
  const s = fill.state();
  if (s === 'pending') return { state: lastPass ? 'timeout' : 'pending' };
  if (s === 'ok') return { state: hasRows ? 'ok' : 'empty' };
  const err = fill.error();
  if (err instanceof SourceError) {
    if (err.kind === 'busy') return { state: 'skipped', skip: 'busy' };
    if (err.kind === 'cooling') return { state: 'skipped', skip: 'cooling' };
    if (err.kind === 'budget') return { state: 'skipped', skip: 'allowance' };
    if (err.kind === 'timeout') return { state: 'timeout' };
  }
  return { state: 'error' };
}

/** Values of the fills that have landed: `settled` has resolved for them, so awaiting it costs nothing. */
async function landed(fills: readonly Running[]): Promise<Map<Running, SourcePage | null>> {
  const out = new Map<Running, SourcePage | null>();
  for (const f of fills) out.set(f, f.fill.state() === 'pending' ? null : await f.fill.settled);
  return out;
}

const indexOf = (s: Planned): IndexId => (s === 'openalex-titles' ? 'openalex' : s);

function clusterKeys(c: Cluster, row: WorkSummary): string[] {
  return [...c.keys, ...rowKeys(row), row.id];
}

async function readMemo(qKey: string): Promise<RouteMemo | null> {
  const key = `rr:route:v1:${qKey}`;
  const local = peekL1<RouteMemo>(key);
  if (local) return local;
  const remote = await redisGetJSON<RouteMemo>(key);
  if (remote) putL1(key, remote, MEMO_TTL_MS);
  return remote;
}

function writeMemo(qKey: string, memo: RouteMemo): void {
  const key = `rr:route:v1:${qKey}`;
  putL1(key, memo, MEMO_TTL_MS);
  void redisSetJSON(key, memo, MEMO_TTL_MS);
}

interface BatchOutcome {
  rows: Scored[];
  runs: Running[];
  values: Map<Running, SourcePage | null>;
  /** True when every source of the batch returned less than a full slice (or failed): a next batch would find nothing new. */
  exhausted: boolean;
  limited: boolean;
}

function rankBatch(
  cands: Candidate[],
  rows: Map<string, WorkSummary>,
  ctx: Ctx,
  sourcesWithRows: number,
  memo: RouteMemo | null,
  placed: Set<string>,
  filters: PostFilter,
  now: Date,
): Scored[] {
  const clusters = cluster(cands, rows);
  const items = clusters
    .map((c) => ({ cluster: c, row: pickPrimary(c, rows) }))
    .filter((it) => it.row.id && !clusterKeys(it.cluster, it.row).some((k) => placed.has(k)));
  const rank: RankContext = {
    terms: ctx.parsed.terms,
    phrases: ctx.parsed.phrases,
    wholeQuery: wholeQueryOf(ctx.input.q),
    sourcesWithRows: Math.max(1, sourcesWithRows),
    lifeShare: memo?.lifeShare ?? null,
    now,
    type: ctx.input.type,
  };
  const scored = scoreAll(items, rank);
  const kept = scored.filter((s) => passesFloor(s, s.cluster, rank, ctx.input.sort) && postFilter(s.row, s.cluster, filters));
  return order(kept, ctx.input.sort);
}

/** The joined list for one request (one pass). */
export async function searchJoined(input: JoinedInput, now = new Date()): Promise<WorkSearchResult> {
  const started = Date.now();
  const pass = Math.max(0, Math.min(3, input.pass));
  const deadline = started + PASS_DEADLINE_MS[pass]!;
  const lastPass = pass === 3;
  const parsed = parseQueryTerms(input.q);
  const ctx: Ctx = {
    input,
    parsed,
    qKey: queryKey(input.q),
    today: now.toISOString().slice(0, 10),
    srcSort: input.sort === 'newest' ? 'newest' : 'relevance',
  };
  const filters: PostFilter = { from: input.from, to: input.to, type: input.type, oa: input.oa, field: input.field };
  const [budget, storedMemo] = await Promise.all([budgetLevel(), readMemo(ctx.qKey)]);
  if (input.page > MAX_JOINED_PAGE) return pastDepth(input, pass, budget);
  let memo = storedMemo;
  const need = PER_PAGE * input.page;

  const placed = new Set<string>();
  const results: Scored[] = [];
  const batches: BatchOutcome[] = [];
  const exhaustedSources = new Set<Planned>();
  let reachedDepth = false;
  let paidSoFar = 0;

  for (let d = 0; d < MAX_BATCHES; d++) {
    const plan = planSources({ source: 'all', sort: input.sort, type: input.type, field: input.field, batch: d }, memo).filter(
      (p) => !exhaustedSources.has(p.source),
    );
    if (plan.length === 0) break;
    let runs = startFills(plan, d, ctx);
    await waitFor(runs, deadline);
    let values = await landed(runs);

    const cands: Candidate[] = [];
    let withRows = 0;
    for (const [, page] of values) {
      if (!page?.candidates.length) continue;
      withRows++;
      cands.push(...page.candidates);
    }
    const enriched = await enrich(cands, { level: budget.level, timeBoxMs: ENRICH_BOX_MS, allowPaid: paidSoFar < PAID_BATCHES_PER_REQUEST });
    paidSoFar += enriched.paidCalls;
    let ranked = rankBatch(cands, enriched.rows, ctx, withRows, memo, placed, filters, now);

    // The first complete batch 0 for a query writes the route memo; it can start arXiv and tighten the PubMed floor.
    const inlinePending = runs.some((r) => r.planned.mode === 'inline' && r.fill.state() === 'pending');
    if (d === 0 && !memo && !inlinePending && input.field == null && input.type !== 'dataset' && input.type !== 'software') {
      const fresh = memoFrom(ranked.map((s) => s.row), now);
      if (fresh) {
        memo = fresh;
        writeMemo(ctx.qKey, fresh);
        if (fresh.lifeShare < 0.2) ranked = rankBatch(cands, enriched.rows, ctx, withRows, memo, placed, filters, now);
        if (memoWantsArxiv(fresh, input.type) && !plan.some((p) => p.source === 'arxiv')) {
          const extra: PlannedSource = { source: 'arxiv', mode: 'background', reason: 'results' };
          runs = [...runs, ...startFills([extra], d, ctx)];
          values = await landed(runs);
        }
      }
    }

    let exhausted = true;
    for (const r of runs) {
      const page = values.get(r) ?? null;
      const state = r.fill.state();
      if (state === 'pending') {
        exhausted = false;
        continue;
      }
      const full = page != null && page.candidates.length >= SLICE[r.planned.source] && r.planned.source !== 'openalex-titles';
      if (full) exhausted = false;
      else if (state === 'ok') exhaustedSources.add(r.planned.source);
      // A failed source is not exhausted: the next pass asks it again.
      if (state === 'error') exhausted = false;
    }
    for (const s of ranked) {
      results.push(s);
      for (const k of clusterKeys(s.cluster, s.row)) placed.add(k);
    }
    batches.push({ rows: ranked, runs, values, exhausted, limited: enriched.limited });

    if (runs.some((r) => r.fill.state() === 'pending')) break;
    if (results.length > need || exhausted) break;
    // Past the deadline the next batch's fills still start (for the next pass) and are reported pending.
    if (d === MAX_BATCHES - 1) reachedDepth = true;
  }

  // No inline source of batch 0 answered (each failed, was skipped as busy, resting or out of allowance, or did not
  // answer by the last pass) and nothing was cached: the search did not happen, which is not "nothing matched".
  const first = batches[0];
  if (first && results.length === 0) {
    const inline = first.runs.filter((r) => r.planned.mode === 'inline');
    const states = inline.map((r) => runState(r.fill, !!first.values.get(r)?.candidates.length, lastPass).state);
    const answered = states.some((st) => st === 'ok' || st === 'empty');
    const waiting = states.some((st) => st === 'pending');
    if (inline.length > 0 && !answered && !waiting) throw notAnswered(inline);
  }

  const sources = sourceRuns(batches, lastPass);
  const pending = [...new Set(sources.filter((s) => s.state === 'pending').map((s) => s.source))];
  const start = PER_PAGE * (input.page - 1);
  const pageRows = results.slice(start, start + PER_PAGE).map((s) => s.row);
  const hasMore = results.length > start + PER_PAGE;

  const notices: SearchNotice[] = [];
  if (reachedDepth && results.length <= start + PER_PAGE) notices.push('depth-limit');
  if (budget.level === 'resting') notices.push('openalex-resting');
  const until = notices.includes('openalex-resting') && budget.until ? new Date(budget.until).toISOString() : null;

  return {
    kind: 'works',
    source: 'all',
    total: results.length,
    exactTotal: false,
    page: input.page,
    perPage: PER_PAGE,
    hasMore,
    results: pageRows,
    years: yearsOf(results.map((s) => s.row)),
    yearsScope: 'results',
    sortApplied: input.sort,
    typeApplied: input.type,
    sources,
    pending,
    pass,
    notices,
    level: budget.level,
    until,
  };
}

/**
 * The error for a search none of whose inline sources answered: a real failure when one failed, else the soonest a
 * skipped source may be asked again (a busy index frees up within seconds), else a timeout.
 */
function notAnswered(inline: readonly Running[]): SourceError {
  const errors = inline.map((r) => r.fill.error()).filter((e): e is SourceError => e instanceof SourceError);
  const failed = errors.find((e) => e.kind === 'down' || e.kind === 'rate-limit' || e.kind === 'bad-request');
  if (failed) return failed;
  const untils = errors.map((e) => e.until).filter((u): u is number => u != null);
  const soonest = untils.length ? Math.min(...untils) : null;
  const first = errors[0];
  if (first) return new SourceError(first.source, 0, first.kind, `no index answered (${first.kind})`, soonest);
  const source = indexOf(inline[0]?.planned.source ?? 'crossref');
  return new SourceError(source, 0, 'timeout', 'no index answered in time');
}

/** A page past `MAX_JOINED_PAGE`: no index is asked, and the page says how deep the joined list goes. */
function pastDepth(input: JoinedInput, pass: number, budget: { level: WorkSearchResult['level'] }): WorkSearchResult {
  return {
    kind: 'works',
    source: 'all',
    total: 0,
    exactTotal: false,
    page: input.page,
    perPage: PER_PAGE,
    hasMore: false,
    results: [],
    years: [],
    yearsScope: 'results',
    sortApplied: input.sort,
    typeApplied: input.type,
    sources: [],
    pending: [],
    pass,
    notices: ['depth-limit'],
    level: budget.level,
    until: null,
  };
}

/** One run per index across the batches: the first batch's state and count, pending when any batch is. */
function sourceRuns(batches: readonly BatchOutcome[], lastPass: boolean): SourceRun[] {
  const byIndex = new Map<IndexId, SourceRun>();
  for (const b of batches) {
    for (const r of b.runs) {
      const id = indexOf(r.planned.source);
      const value = b.values.get(r) ?? null;
      const { state, skip } = runState(r.fill, !!value?.candidates.length, lastPass);
      const prev = byIndex.get(id);
      if (!prev) {
        byIndex.set(id, { source: id, state, ...(skip ? { skip } : {}), total: value?.total ?? null, reason: r.planned.reason });
        continue;
      }
      if (state === 'pending' || (prev.state === 'empty' && state === 'ok')) prev.state = state;
      if (prev.total == null && value?.total != null) prev.total = value.total;
    }
  }
  return [...byIndex.values()];
}

/** Papers per year among the rows gathered, oldest first. */
export function yearsOf(rows: readonly WorkSummary[]): YearCount[] {
  const counts = new Map<number, number>();
  for (const r of rows) if (r.year != null) counts.set(r.year, (counts.get(r.year) ?? 0) + 1);
  return [...counts.entries()].sort((a, b) => a[0] - b[0]).map(([year, count]) => ({ year, count }));
}
