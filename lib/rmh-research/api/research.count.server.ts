import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { cached } from '@/lib/cached.server';
import { countApi, type CountResponse } from '@/lib/rmh-research/scholar.contract';
import { countWorksFor } from '@/lib/rmh-research/scholar/count.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { queryKey } from '@/lib/rmh-research/scholar/search/query';
import { countQuery } from '@/lib/rmh-research/scholar/schemas';

const HOUR = 3_600_000;
/** A count is kept 24 hours; a refusal for the day's credits is asked again in ten minutes. */
const KEEP_MS = 24 * HOUR;
const BUDGET_KEEP_MS = 10 * 60_000;

/**
 * Ninety counts a minute per visitor: a question of four conditions asks four, and typing settles a few times.
 * The answers are shared and kept a day, so repeated questions are free.
 */
const COUNT_LIMIT = { policy: 'read', limit: 90, windowMs: 60_000, prefix: 'research-count' } as const;

/**
 * GET /api/research/count: how many works fall under some conditions (words by title match, free; filters alone one
 * credit through the OpenAlex page lane; PubMed's own count where PubMed was picked). Cached 24 hours under the
 * normalised conditions. A null `count` says why: the credit gate is closed ('budget') or the source cannot count that
 * condition ('source'). A source that is down answers the same null, kept for nothing.
 */
export const route = apiRoute('/api/research/count', {
  GET: implement(
    countApi,
    {
      auth: 'none',
      rateLimit: COUNT_LIMIT,
      query: countQuery,
      cache: { visibility: 'public', maxAge: 600, sMaxAge: 3600, staleWhileRevalidate: 86400 },
    },
    async ({ query }): Promise<CountResponse> => {
      const source = query.source === 'pubmed' ? 'pubmed' : 'openalex';
      const key = [
        'rr:count:v1',
        source,
        queryKey(query.q ?? ''),
        query.field ?? '',
        query.from ?? '',
        query.to ?? '',
        query.oa ?? '',
        query.type ?? '',
      ].join('|');
      try {
        return await cached<CountResponse>(
          key,
          KEEP_MS,
          async () => ({ ...(await countWorksFor({ ...query, source })), readAt: new Date().toISOString() }),
          {
            tags: ['rr-count'],
            ttlFor: (v) => ((v as CountResponse).reason === 'budget' ? BUDGET_KEEP_MS : KEEP_MS),
          },
        );
      } catch (err) {
        if (!(err instanceof SourceError)) throw err;
        return { count: null, basis: query.q ? (source === 'pubmed' ? 'pubmed' : 'titles') : 'filters', reason: 'source', readAt: new Date().toISOString() };
      }
    },
  ),
});
