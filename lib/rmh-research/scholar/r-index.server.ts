/**
 * The r-index of a real researcher, measured from OpenAlex.
 *
 * The rules are the house's (`lib/rmh-research/r-index.ts`): a citation
 * resonates when it is INDEPENDENT (the citing paper shares no author with the
 * cited one), LIVE (the citing paper was itself cited, or is too recent to
 * have been: `GRACE_YEARS`) and it counts double when CARRIED (it comes from
 * another of OpenAlex's 26 fields). A researcher has r-index r when r of their
 * papers each have a resonance of at least r.
 *
 * Measured with counts, not downloads. For each paper, two `group_by` requests
 * count its citing papers with none of its authors, split by the citing
 * paper's field: one for citing papers that have been cited, one for recent
 * uncited ones. Same-field rows are live; other-field rows are live and
 * carried. One difference from the house archive, said on the page: "was
 * itself cited" counts any citation of the citing paper, since OpenAlex cannot
 * tell us cheaply whether that second citation was independent too.
 *
 * Pruning keeps it bounded. Papers are taken most cited first, and a paper's
 * resonance can be at most `CARRIED_WEIGHT` times its citations, so once that
 * ceiling falls below r + 1 no later paper can raise r and the run stops.
 * A researcher with an h-index near 150 takes about 500 requests; most take
 * under 100.
 */
import { CARRIED_WEIGHT, GRACE_YEARS, indexCut } from '../r-index';
import { fieldById, parseFieldId } from './fields';
import { shortId } from './ids';
import { oaGet, type RawWork } from './openalex.server';
import type { FieldRef, PaperResonance, RIndexState } from './types';

/** The most papers read for one researcher (OpenAlex pages of 200, without a key, stop at 10,000 rows). */
const MAX_PAPERS = 2000;
/** Author ids written into one negated filter; a paper with more authors is matched on its first 60. */
const MAX_NEGATED_AUTHORS = 60;
const CONCURRENCY = 4;
/** Papers kept in the stored core list. */
const CORE_KEEP = 60;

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

/** Resonance of one paper. Exported for tests. */
export async function measurePaper(
  work: RawWork,
  year: number,
  signal?: AbortSignal,
): Promise<{ resonance: PaperResonance; reach: Map<number, number> }> {
  const id = shortId(work.id) ?? '';
  const authors = [
    ...new Set((work.authorships ?? []).map((a) => shortId(a.author?.id)).filter((a): a is string => !!a)),
  ].slice(0, MAX_NEGATED_AUTHORS);
  const ownField = parseFieldId(work.primary_topic?.field?.id);
  const independent = authors.length ? `,authorships.author.id:!${authors.join('|')}` : '';
  const base = `cites:${id}${independent}`;
  const [cited, recent] = await Promise.all([
    oaGet<RawGroups>('/works', { filter: `${base},cited_by_count:>0`, group_by: 'primary_topic.field.id' }, { signal }),
    oaGet<RawGroups>(
      '/works',
      { filter: `${base},cited_by_count:0,publication_year:>${year - GRACE_YEARS}`, group_by: 'primary_topic.field.id' },
      { signal },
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
  // A paper with no field cannot be crossed out of one: nothing it receives is carried.
  const carried = ownField == null ? 0 : live - same;
  return {
    resonance: {
      id,
      title: (work.display_name ?? '').replace(/<\/?[a-z][^>]*>/gi, '').trim(),
      year: work.publication_year ?? null,
      field: fieldRef(ownField),
      raw: work.cited_by_count ?? 0,
      live,
      carried,
      score: live + carried * (CARRIED_WEIGHT - 1),
    },
    reach,
  };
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
      { signal },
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

/** Measure a researcher. Resolves with the finished state; throws if OpenAlex fails or the signal aborts. */
export async function measureResearcher(authorAddress: string, opts: MeasureOptions): Promise<RIndexState> {
  const authorId = shortId(authorAddress);
  if (!authorId?.startsWith('A')) throw new Error('Not an OpenAlex author id');
  const papers = await listPapers(authorId, opts.signal);
  const h = indexCut(papers.map((p) => p.cited_by_count ?? 0));
  const measured: PaperResonance[] = [];
  const reach = new Map<number, number>();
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
      for (const { resonance, reach: paperReach } of results) {
        measured.push(resonance);
        for (const [f, n] of paperReach) reach.set(f, (reach.get(f) ?? 0) + n);
      }
    }
    await opts.onProgress?.(state('running', i));
  }
  return state('done', papers.length);
}
