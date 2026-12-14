/**
 * The OpenAlex lists the pages show: a paper's citations and references, a researcher's papers, a field's feed and
 * the home page's pulse. Each costs a credit or two in the `page` lane, so each is kept stale-while-revalidate for
 * weeks: a refusal keeps the stale copy serving. With no copy at all, a list falls back to its free top ten
 * (`topByFilter`, `mode: 'top'`) and says when the full list is back (`until`).
 */
import { cachedSWR } from '@/lib/cached.server';
import type { FieldFeedResponse, PulseResponse, WorkListResponse, WorkTimeResponse } from '../scholar.contract';
import { fieldBySlug } from './fields';
import { budgetLevel } from './net/budget.server';
import { SourceError } from './net/http.server';
import {
  citationsFilter,
  fetchAuthorWorks,
  fetchCitations,
  fetchFieldFeed,
  fetchPulse,
  fetchYearCounts,
  fieldFeedFilter,
  getResearcher,
  rowSingle,
  titlesAutocomplete,
} from './openalex.server';
import { candidateToRow, titleCandidate } from './search/candidate';
import { readRows, writeRow } from './search/enrich.server';
import { fullWork, windowStart } from './service.server';
import type { WorkSummary } from './types';

const DAY = 86_400_000;
const PER_PAGE = 20;
/** Free singles a top list may run to fill its rows, and how long they may take together. */
const TOP_SINGLES = 10;
const TOP_BOX_MS = 2_000;

function isoOrNull(ms: number | null | undefined): string | null {
  return ms ? new Date(ms).toISOString() : null;
}

/** When the full list is back: the credit gate's reopening (a failing or resting OpenAlex has no promised time). */
async function untilOf(err: unknown): Promise<string | null> {
  if (err instanceof SourceError && err.kind === 'budget' && err.until) return isoOrNull(err.until);
  return isoOrNull((await budgetLevel()).until);
}

/**
 * The ten most cited works matching an OpenAlex filter, free: autocomplete with no query. Rows come from the row cache,
 * then free singles (at most 10 within 2 s); a row neither has is built from the autocomplete hit (title, citations,
 * the byline from its hint).
 */
export async function topByFilter(filter: string): Promise<WorkSummary[]> {
  const hits = await titlesAutocomplete('', filter);
  const ids = hits.map((h) => h.id);
  const cached = await readRows(ids);
  const missing = ids.filter((id) => !cached.has(id)).slice(0, TOP_SINGLES);
  const fetched = new Map<string, WorkSummary>();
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
    await Promise.race([singles, new Promise<void>((resolve) => (timer = setTimeout(resolve, TOP_BOX_MS)))]);
    if (timer) clearTimeout(timer);
  }
  return hits.map((h, i) => cached.get(h.id) ?? fetched.get(h.id) ?? candidateToRow(titleCandidate(h, i + 1, 'other')));
}

async function topList(filter: string, page: number, err: unknown): Promise<WorkListResponse> {
  const until = await untilOf(err);
  // The top form has one page: the ten most cited.
  const results = page === 1 ? await topByFilter(filter) : [];
  return { total: results.length, page, perPage: PER_PAGE, results, mode: 'top', until };
}

const empty = (page: number): WorkListResponse => ({ total: 0, page, perPage: PER_PAGE, results: [], mode: 'full', until: null });

/** The OpenAlex id behind a work address: itself for `W…`, else the record's, else null (no OpenAlex lists). */
async function openAlexWorkId(address: string): Promise<string | null> {
  const a = address.trim();
  if (/^W\d+$/i.test(a)) return a.toUpperCase();
  const work = await fullWork(a);
  return work?.ids.openalex ?? null;
}

/** Papers that cite a work, or the papers it cites, most cited first. */
export async function workCitations(address: string, dir: 'cited-by' | 'references', page: number): Promise<WorkListResponse> {
  const id = await openAlexWorkId(address);
  if (!id) return empty(page);
  try {
    const list = await cachedSWR(`rr:list:v1:cites:${dir}:${id}:${page}`, { ttlMs: 3 * DAY, swrMs: 11 * DAY }, () =>
      fetchCitations(id, dir, page, PER_PAGE),
    );
    return { ...list, mode: 'full', until: null };
  } catch (err) {
    if (!(err instanceof SourceError) || err.source !== 'openalex') throw err;
    return topList(citationsFilter(id, dir), page, err);
  }
}

/** A researcher's papers, most cited or newest first. */
export async function researcherWorks(address: string, page: number, sort: 'cited' | 'newest'): Promise<WorkListResponse> {
  const a = address.trim();
  const id = /^A\d+$/i.test(a) ? a.toUpperCase() : ((await getResearcher(a))?.id ?? null);
  if (!id) return empty(page);
  try {
    const list = await cachedSWR(`rr:list:v1:author:${id}:${sort}:${page}`, { ttlMs: 3 * DAY, swrMs: 11 * DAY }, () =>
      fetchAuthorWorks(id, page, sort, PER_PAGE),
    );
    return { ...list, mode: 'full', until: null };
  } catch (err) {
    if (!(err instanceof SourceError) || err.source !== 'openalex') throw err;
    return topList(`author.id:${id}`, page, err);
  }
}

/** A field's most cited papers of the last twelve months and its busiest topics. Null for an unknown slug. */
export async function fieldFeedSWR(slug: string, now = new Date()): Promise<FieldFeedResponse | null> {
  const field = fieldBySlug(slug);
  if (!field) return null;
  const head = { field: { id: field.id, name: field.name, slug: field.slug, domain: field.domain } };
  const since = windowStart(now, 12);
  try {
    // One key per field: the stored feed carries its own window, so last month's feed serves while this month's loads.
    const feed = await cachedSWR(`rr:field:v2:${field.id}`, { ttlMs: 7 * DAY, swrMs: 23 * DAY }, () => fetchFieldFeed(field.id, since));
    return { ...head, since: feed.since, total: feed.total, results: feed.results, topTopics: feed.topTopics, mode: 'full', until: null };
  } catch (err) {
    if (!(err instanceof SourceError) || err.source !== 'openalex') throw err;
    const results = await topByFilter(fieldFeedFilter(field.id, since));
    return { ...head, since, total: results.length, results, topTopics: [], mode: 'top', until: await untilOf(err) };
  }
}

/**
 * The whole index lately (the home page's folders and front table). It has no top form: with no copy and a refusal it
 * is the empty pulse in `mode: 'top'`, and the page hides the figure.
 */
export async function pulseSWR(now = new Date()): Promise<PulseResponse> {
  const since = windowStart(now, 3);
  try {
    const pulse = await cachedSWR('rr:pulse:v2', { ttlMs: 3 * DAY, swrMs: 27 * DAY }, () => fetchPulse(since));
    return { ...pulse, mode: 'full', until: null };
  } catch (err) {
    if (!(err instanceof SourceError) || err.source !== 'openalex') throw err;
    return { since, total: 0, results: [], fields: [], mode: 'top', until: await untilOf(err) };
  }
}

/**
 * A paper's time: works citing it and works it cites, per publication year. Two `group_by` calls in the page lane (1
 * credit each, admitted by the credit gate like every list), kept 24 hours with a stale copy for two more so a
 * refusal keeps serving it. With no copy and a refusal, or a record OpenAlex has no id for, it is the uncounted form:
 * no years, and when to ask again.
 */
export async function workTime(address: string): Promise<WorkTimeResponse> {
  const none = (until: string | null): WorkTimeResponse => ({ mode: 'uncounted', citing: [], references: [], readAt: null, until });
  const id = await openAlexWorkId(address);
  if (!id) return none(null);
  try {
    const time = await cachedSWR(`rr:time:v1:${id}`, { ttlMs: DAY, swrMs: 2 * DAY }, async () => {
      const [citing, references] = await Promise.all([
        fetchYearCounts(citationsFilter(id, 'cited-by')),
        fetchYearCounts(citationsFilter(id, 'references')),
      ]);
      return { citing, references, readAt: new Date().toISOString() };
    });
    return { mode: 'full', ...time, until: null };
  } catch (err) {
    if (!(err instanceof SourceError) || err.source !== 'openalex') throw err;
    return none(await untilOf(err));
  }
}
