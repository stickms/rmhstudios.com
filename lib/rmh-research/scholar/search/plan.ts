/**
 * Which indexes a joined search asks, and how: pure, so the routing is pinned by tests.
 *
 * Crossref always (every field has DOIs). OpenAlex's free title autocomplete on the first batch (it finds books and
 * humanities records without DOIs). PubMed for the life sciences, health and psychology, or when no field is chosen.
 * DataCite for datasets and software. arXiv in the background, for the fields it covers, or when the results of the
 * same query show it would help (`RouteMemo`): that is how "transformer attention" reaches arXiv with no keyword list.
 * Europe PMC is never in the joined list: it is slow, and PubMed covers its field. The reader can pick it.
 */
import type { IndexId, SearchSource, TypeFilter } from '../sources';
import type { SourceRun, WorkSort, WorkSummary } from '../types';

export interface PlanInput {
  source: SearchSource;
  sort: WorkSort;
  type: TypeFilter;
  field: number | null;
  batch: number;
}

/** What the first results of a query showed about its fields, kept for 7 days (`rr:route:v1:<queryKey>`). */
export interface RouteMemo {
  lifeShare: number;
  arxivShare: number;
  at: string;
}

export interface PlannedSource {
  source: IndexId | 'openalex-titles';
  mode: 'inline' | 'background';
  reason: SourceRun['reason'];
}

/** Computing (17), mathematics (26), physics and astronomy (31), economics (20), engineering (22), materials (25), decision sciences (18). */
export const ARXIV_FIELDS = new Set([17, 26, 31, 20, 22, 25, 18]);
/** OpenAlex domains 1 (life sciences) and 4 (health sciences), plus psychology (32). */
export const LIFE_FIELDS = new Set([11, 13, 24, 28, 30, 27, 29, 34, 35, 36, 32]);

/** The share of rows in arXiv's fields at which arXiv is asked, and the lower share for a preprint search. */
export const ARXIV_SHARE = 0.3;
export const ARXIV_SHARE_PREPRINTS = 0.15;

export function planSources(input: PlanInput, memo: RouteMemo | null): PlannedSource[] {
  const out: PlannedSource[] = [];
  const { type, field } = input;
  if (type !== 'software') out.push({ source: 'crossref', mode: 'inline', reason: 'always' });
  if (input.batch === 0 && input.sort !== 'newest' && type !== 'software') {
    out.push({ source: 'openalex-titles', mode: 'inline', reason: 'always' });
  }
  if ((field == null || LIFE_FIELDS.has(field)) && (type === 'any' || type === 'article' || type === 'preprint')) {
    out.push({ source: 'pubmed', mode: 'inline', reason: field == null ? 'always' : 'field' });
  }
  if (type === 'dataset' || type === 'software') out.push({ source: 'datacite', mode: 'inline', reason: 'type' });
  if (type === 'any' || type === 'article' || type === 'preprint') {
    if (field != null && ARXIV_FIELDS.has(field)) out.push({ source: 'arxiv', mode: 'background', reason: 'field' });
    else if (field == null && memo && (memo.arxivShare >= ARXIV_SHARE || (type === 'preprint' && memo.arxivShare >= ARXIV_SHARE_PREPRINTS))) {
      out.push({ source: 'arxiv', mode: 'background', reason: 'results' });
    }
  }
  return out;
}

/** Whether a memo just written calls for arXiv on a query that did not ask it. */
export function memoWantsArxiv(memo: RouteMemo, type: TypeFilter): boolean {
  if (type !== 'any' && type !== 'article' && type !== 'preprint') return false;
  return memo.arxivShare >= ARXIV_SHARE || (type === 'preprint' && memo.arxivShare >= ARXIV_SHARE_PREPRINTS);
}

/** The memo from the best enriched rows that have a field: the top 20. Null when none has one. */
export function memoFrom(rows: readonly WorkSummary[], now = new Date()): RouteMemo | null {
  const withField = rows.filter((r) => r.field != null).slice(0, 20);
  if (withField.length === 0) return null;
  const life = withField.filter((r) => LIFE_FIELDS.has(r.field!.id)).length;
  const arxiv = withField.filter((r) => ARXIV_FIELDS.has(r.field!.id)).length;
  return { lifeShare: life / withField.length, arxivShare: arxiv / withField.length, at: now.toISOString() };
}
