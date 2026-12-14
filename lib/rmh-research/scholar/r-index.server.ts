/**
 * The r-index of a real researcher, measured from OpenAlex.
 *
 * The rules are the house's (`lib/rmh-research/r-index.ts`): a citation resonates when it is INDEPENDENT (the citing
 * paper shares no author with the cited one), LIVE (the citing paper was itself cited, or is too recent to have been:
 * `GRACE_YEARS`) and it counts double when CARRIED (it comes from another of OpenAlex's 26 fields). A researcher has
 * r-index r when r of their papers each have a resonance of at least r.
 *
 * Measured with counts, not downloads, and with free counts at that (metric 'r2'). For each paper, four exact counts
 * from OpenAlex's free autocomplete: citing papers with none of its authors that were cited, the recent uncited ones,
 * and the same two within the paper's own field. Live is the first two; carried is live minus the same-field part.
 * Where OpenAlex refuses a count's filter, the paper falls back to the old two `group_by` requests (2 credits).
 *
 * One difference from the house archive, said on the page: "was itself cited" counts any citation of the citing
 * paper, since OpenAlex cannot tell cheaply whether that second citation was independent too. Citing papers with no
 * field count as carried (about 0.03% of citations in the probe).
 *
 * Pruning keeps it bounded. Papers are taken most cited first, and a paper's resonance can be at most `CARRIED_WEIGHT`
 * times its citations, so once that ceiling falls below r + 1 no later paper can raise r and the run stops. Each
 * paper's counts are cached for 35 days, so a resumed or repeated run costs nothing for what it measured already.
 */
import { cached } from '@/lib/cached.server';
import { CARRIED_WEIGHT, GRACE_YEARS, indexCut } from '../r-index';
import { fieldById, parseFieldId } from './fields';
import { shortId } from './ids';
import { budgetLevel } from './net/budget.server';
import { SourceError } from './net/http.server';
import { countWorks, oaGet, type RawWork } from './openalex.server';
import type { FieldRef, PaperResonance, RIndexState } from './types';

/** The most papers read for one researcher (OpenAlex pages of 200, without a key, stop at 10,000 rows). */
const MAX_PAPERS = 2000;
/** Author ids written into one negated filter; a paper with more authors is matched on its first 60. */
const MAX_NEGATED_AUTHORS = 60;
const CONCURRENCY = 4;
/** Papers kept in the stored core list. */
const CORE_KEEP = 60;
/** Core papers whose citing fields make the reach figure. */
const REACH_PAPERS = 12;
/** Reach (1 credit a paper) is measured only when this share of the day's credits remains. */
const REACH_MIN_SHARE = 0.4;
const PAPER_TTL_MS = 35 * 24 * 3_600_000;

interface RawGroups {
  group_by?: { key: string; count: number }[] | null;
}
interface RawWorkList {
  meta?: { count?: number } | null;
  results?: RawWork[] | null;
}

export interface MeasureOptions {
  /** The current year, passed in so the grace window is testable. */
  year: number;
  signal?: AbortSignal | undefined;
  /** Called after every batch with the state so far. */
  onProgress?: ((state: RIndexState) => void | Promise<void>) | undefined;
}

function fieldRef(id: number | null): FieldRef | null {
  const f = fieldById(id);
  return f ? { id: f.id, name: f.name } : null;
}

/** The filter of a paper's independent citations: `cites:W` without any of its (first 60) authors. */
export function independentBase(work: RawWork): string {
  const id = shortId(work.id) ?? '';
  const authors = [...new Set((work.authorships ?? []).map((a) => shortId(a.author?.id)).filter((a): a is string => !!a))].slice(
    0,
    MAX_NEGATED_AUTHORS,
  );
  const independent = authors.length ? `,authorships.author.id:!${authors.join('|')}` : '';
  return `cites:${id}${independent}`;
}

function resonanceOf(work: RawWork, ownField: number | null, live: number, same: number): PaperResonance {
  // A paper with no field cannot be crossed out of one: nothing it receives is carried.
  const carried = ownField == null ? 0 : live - same;
  return {
    id: shortId(work.id) ?? '',
    title: (work.display_name ?? '').replace(/<\/?[a-z][^>]*>/gi, '').trim(),
    year: work.publication_year ?? null,
    field: fieldRef(ownField),
    raw: work.cited_by_count ?? 0,
    live,
    carried,
    score: live + carried * (CARRIED_WEIGHT - 1),
  };
}

/** Resonance of one paper from four free counts (two when the paper has no field). */
export async function measurePaperCounts(work: RawWork, year: number, opts: { signal?: AbortSignal | undefined } = {}): Promise<PaperResonance> {
  const base = independentBase(work);
  const ownField = parseFieldId(work.primary_topic?.field?.id);
  const recent = `cited_by_count:0,publication_year:>${year - GRACE_YEARS}`;
  const count = (filter: string) => countWorks(filter, { lane: 'job', signal: opts.signal });
  const [liveCited, liveRecent, sameCited, sameRecent] = await Promise.all([
    count(`${base},cited_by_count:>0`),
    count(`${base},${recent}`),
    ownField != null ? count(`${base},cited_by_count:>0,primary_topic.field.id:${ownField}`) : Promise.resolve(0),
    ownField != null ? count(`${base},${recent},primary_topic.field.id:${ownField}`) : Promise.resolve(0),
  ]);
  return resonanceOf(work, ownField, liveCited + liveRecent, sameCited + sameRecent);
}

/** Live citations of one paper by citing field: one `group_by` (1 credit, `job` lane). */
export async function measureReach(work: RawWork, signal?: AbortSignal): Promise<Map<number, number>> {
  const groups = await oaGet<RawGroups>(
    '/works',
    { filter: `${independentBase(work)},cited_by_count:>0`, group_by: 'primary_topic.field.id', include_xpac: 'true' },
    { lane: 'job', kind: 'group', signal },
  );
  const reach = new Map<number, number>();
  for (const g of groups?.group_by ?? []) {
    const f = parseFieldId(g.key);
    if (f != null) reach.set(f, (reach.get(f) ?? 0) + g.count);
  }
  return reach;
}

/** The old method, kept as the fallback when OpenAlex refuses a count's filter: two `group_by` requests (2 credits). */
export async function measurePaperGroups(work: RawWork, year: number, signal?: AbortSignal): Promise<{ resonance: PaperResonance; reach: Map<number, number> }> {
  const base = independentBase(work);
  const ownField = parseFieldId(work.primary_topic?.field?.id);
  const [cited, recent] = await Promise.all([
    // include_xpac, as the counts and the reach have it: autocomplete counts take in xpac works, so the fallback
    // measures the same corpus and one run never mixes two.
    oaGet<RawGroups>(
      '/works',
      { filter: `${base},cited_by_count:>0`, group_by: 'primary_topic.field.id', include_xpac: 'true' },
      { lane: 'job', kind: 'group', signal },
    ),
    oaGet<RawGroups>(
      '/works',
      { filter: `${base},cited_by_count:0,publication_year:>${year - GRACE_YEARS}`, group_by: 'primary_topic.field.id', include_xpac: 'true' },
      { lane: 'job', kind: 'group', signal },
    ),
  ]);
  let live = 0;
  let same = 0;
  const reach = new Map<number, number>();
  for (const g of [...(cited?.group_by ?? []), ...(recent?.group_by ?? [])]) {
    live += g.count;
    const f = parseFieldId(g.key);
    if (f != null) reach.set(f, (reach.get(f) ?? 0) + g.count);
    if (ownField != null && f === ownField) same += g.count;
  }
  return { resonance: resonanceOf(work, ownField, live, same), reach };
}

/** One paper's resonance, cached for 35 days: counts, or the group fallback when a count's filter is refused. */
export function measurePaper(work: RawWork, year: number, signal?: AbortSignal): Promise<PaperResonance> {
  const id = shortId(work.id) ?? '';
  return cached(`rr:ri:paper:v2:${id}:${year}`, PAPER_TTL_MS, async () => {
    try {
      return await measurePaperCounts(work, year, { signal });
    } catch (err) {
      if (err instanceof SourceError && err.kind === 'bad-request') return (await measurePaperGroups(work, year, signal)).resonance;
      throw err;
    }
  });
}

async function listPapers(authorId: string, signal?: AbortSignal): Promise<RawWork[]> {
  const out: RawWork[] = [];
  for (let page = 1; out.length < MAX_PAPERS; page++) {
    const list = await oaGet<RawWorkList>(
      '/works',
      {
        filter: `author.id:${authorId},cited_by_count:>0`,
        sort: 'cited_by_count:desc',
        page,
        'per-page': 200,
        select: 'id,display_name,publication_year,cited_by_count,authorships,primary_topic',
      },
      { lane: 'job', kind: 'list', signal },
    );
    const rows = list?.results ?? [];
    out.push(...rows);
    if (rows.length < 200 || out.length >= (list?.meta?.count ?? 0)) break;
  }
  return out;
}

export function emptyState(authorId: string, status: RIndexState['status']): RIndexState {
  return {
    authorId,
    status,
    progress: { done: 0, total: 0 },
    r: 0,
    h: null,
    core: [],
    totals: { raw: 0, live: 0, carried: 0, score: 0 },
    reach: [],
    computedAt: null,
    error: null,
    metric: 'r2',
    reachFrom: 0,
  };
}

/** Papers that could still change r: those whose ceiling reaches r + 1. */
function stillOpen(papers: readonly RawWork[], from: number, r: number): number {
  let n = 0;
  for (let i = from; i < papers.length; i++) {
    if (CARRIED_WEIGHT * (papers[i]?.cited_by_count ?? 0) >= r + 1) n++;
    else break;
  }
  return n;
}

/**
 * Measure a researcher. Resolves with the finished state; throws `SourceError` if OpenAlex fails or refuses (kind
 * 'budget': the store waits for the reset and resumes from the per-paper cache), or the signal's reason if it aborts.
 */
export async function measureResearcher(authorAddress: string, opts: MeasureOptions): Promise<RIndexState> {
  const authorId = shortId(authorAddress);
  if (!authorId?.startsWith('A')) throw new Error('Not an OpenAlex author id');
  const papers = await listPapers(authorId, opts.signal);
  const h = indexCut(papers.map((p) => p.cited_by_count ?? 0));
  const measured: PaperResonance[] = [];
  const byId = new Map(papers.map((p) => [shortId(p.id) ?? '', p]));
  let reach = new Map<number, number>();
  let reachFrom = 0;
  const state = (status: RIndexState['status'], nextIndex: number): RIndexState => {
    const r = indexCut(measured.map((m) => m.score));
    const totals = measured.reduce(
      (t, m) => ({ raw: t.raw + m.raw, live: t.live + m.live, carried: t.carried + m.carried, score: t.score + m.score }),
      { raw: 0, live: 0, carried: 0, score: 0 },
    );
    return {
      authorId,
      status,
      progress: { done: measured.length, total: measured.length + (status === 'done' ? 0 : stillOpen(papers, nextIndex, r)) },
      r,
      h,
      core: [...measured].sort((a, b) => b.score - a.score).slice(0, status === 'done' ? CORE_KEEP : 12),
      totals,
      reach: [...reach.entries()]
        .sort((a, b) => b[1] - a[1])
        .flatMap(([id, count]) => {
          const field = fieldRef(id);
          return field ? [{ field, count }] : [];
        }),
      computedAt: null,
      error: null,
      metric: 'r2',
      reachFrom,
    };
  };

  let i = 0;
  while (i < papers.length) {
    opts.signal?.throwIfAborted();
    const r = indexCut(measured.map((m) => m.score));
    const batch: RawWork[] = [];
    while (i < papers.length && batch.length < CONCURRENCY * 2) {
      const p = papers[i];
      if (!p || CARRIED_WEIGHT * (p.cited_by_count ?? 0) < r + 1) {
        i = papers.length;
        break;
      }
      batch.push(p);
      i++;
    }
    if (batch.length === 0) break;
    for (let k = 0; k < batch.length; k += CONCURRENCY) {
      const results = await Promise.all(batch.slice(k, k + CONCURRENCY).map((w) => measurePaper(w, opts.year, opts.signal)));
      measured.push(...results);
    }
    await opts.onProgress?.(state('running', i));
  }

  // Where the strongest papers travelled: 1 credit a paper, only while the day's credits are plentiful.
  const { share } = await budgetLevel();
  if (share >= REACH_MIN_SHARE) {
    const strongest = [...measured]
      .sort((a, b) => b.score - a.score)
      .slice(0, REACH_PAPERS)
      .flatMap((m) => {
        const w = byId.get(m.id);
        return w && m.live > 0 ? [w] : [];
      });
    try {
      const maps = await Promise.all(strongest.map((w) => measureReach(w, opts.signal)));
      reach = new Map();
      for (const m of maps) for (const [f, n] of m) reach.set(f, (reach.get(f) ?? 0) + n);
      reachFrom = strongest.length;
    } catch (err) {
      // A refused or failed reach leaves the r-index whole: the figure is simply not shown.
      if (!(err instanceof SourceError)) throw err;
      reach = new Map();
      reachFrom = 0;
    }
  }
  return state('done', papers.length);
}
