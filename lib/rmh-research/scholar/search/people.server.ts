/**
 * Researcher search. The first page is OpenAlex's free researcher autocomplete (10 rows), re-ranked so a one-paper
 * stray does not sit above the person the reader meant, with full rows from one batch request (1 credit). Page n
 * after it is `/authors?search=` page n-1 in the capped `search` lane (10 credits), without the people page 1 already
 * showed, so the fuller search starts from its own first result and nobody is skipped; when that lane is closed the
 * page says only the top ten can be shown now, and until when.
 */
import { cached } from '@/lib/cached.server';
import { orFallback } from '@/lib/errors/settle';
import { budgetLevel } from '../net/budget.server';
import { SourceError } from '../net/http.server';
import { authorRowSingle, authorRowsByIds, authorsAutocomplete, rerankAuthorHits, searchAuthorsPage, type AuthorHit } from '../openalex.server';
import type { AuthorSearchResult, ResearcherSummary } from '../types';

export const PEOPLE_PER_PAGE = 20;
const TOP_TTL_MS = 6 * 3_600_000;
/** Free singles when the enrich lane is closed, and how long they may take together. */
const REFUSED_SINGLES = 10;
const REFUSED_BOX_MS = 2_000;

export interface PeopleInput {
  q: string;
  page: number;
  field: number | null;
}

/** A row from the autocomplete hit alone, for a researcher whose full row did not arrive. */
export function thinResearcher(hit: AuthorHit): ResearcherSummary {
  return { id: hit.id, name: hit.name, orcid: null, institution: null, works: hit.works, citations: hit.citations, h: null, fields: [], topTopics: [] };
}

function isClosedLane(err: unknown): boolean {
  return err instanceof SourceError && err.source === 'openalex' && err.kind === 'budget';
}

async function boxed<T>(p: Promise<T>, ms: number, fallback: T): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const out = await Promise.race([p, new Promise<T>((resolve) => (timer = setTimeout(() => resolve(fallback), ms)))]);
  if (timer) clearTimeout(timer);
  return out;
}

/** Full rows for the hits: one batch, or free singles when the enrich lane is closed. */
async function rowsFor(hits: readonly AuthorHit[]): Promise<{ rows: ResearcherSummary[]; complete: boolean }> {
  const ids = hits.map((h) => h.id);
  let found: Map<string, ResearcherSummary>;
  let complete = true;
  try {
    found = await authorRowsByIds(ids);
  } catch (err) {
    if (!isClosedLane(err)) throw err;
    complete = false;
    found = new Map();
    const singles = ids.slice(0, REFUSED_SINGLES).map((id) =>
      authorRowSingle(id).then(
        (row) => {
          if (row) found.set(id, row);
        },
        () => undefined,
      ),
    );
    await boxed(Promise.all(singles), REFUSED_BOX_MS, []);
  }
  return { rows: hits.map((h) => found.get(h.id) ?? thinResearcher(h)), complete };
}

function topTen(q: string, field: number | null): Promise<ResearcherSummary[]> {
  return cached(
    `rr:people:v1:${JSON.stringify({ q: q.trim().toLowerCase(), field })}`,
    TOP_TTL_MS,
    async () => {
      const hits = rerankAuthorHits(q, await authorsAutocomplete(q, field));
      const { rows, complete } = await rowsFor(hits);
      return { rows, complete };
    },
    // Rows cut short by a closed lane are not kept: the next reader gets the full ones.
    { shouldCache: (v) => (v as { complete?: boolean } | null)?.complete === true },
  ).then((v) => v.rows);
}

export async function findResearchers(input: PeopleInput): Promise<AuthorSearchResult> {
  const base = { kind: 'authors' as const, source: 'openalex' as const, page: input.page, perPage: PEOPLE_PER_PAGE, years: [] };
  if (input.page <= 1) {
    const rows = await topTen(input.q, input.field);
    return { ...base, total: rows.length, exactTotal: false, hasMore: rows.length >= 10, results: rows, notices: [], until: null };
  }
  try {
    const [res, top] = await Promise.all([searchAuthorsPage(input.q, input.page - 1, input.field), orFallback(topTen(input.q, input.field), [] as ResearcherSummary[], { source: 'rmh-research:people-top-ten' })]);
    const shown = new Set(top.map((r) => r.id));
    return {
      ...base,
      total: res.total,
      exactTotal: true,
      hasMore: PEOPLE_PER_PAGE * (input.page - 1) < res.total,
      results: res.rows.filter((r) => !shown.has(r.id)),
      notices: [],
      until: null,
    };
  } catch (err) {
    if (!isClosedLane(err)) throw err;
    const { until } = await budgetLevel();
    const at = (err as SourceError).until ?? until;
    return { ...base, total: 0, exactTotal: false, hasMore: false, results: [], notices: ['people-top-only'], until: at ? new Date(at).toISOString() : null };
  }
}
