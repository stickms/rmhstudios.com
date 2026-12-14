import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { searchApi } from '@/lib/rmh-research/scholar.contract';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { searchQuery } from '@/lib/rmh-research/scholar/schemas';
import { measuredR } from '@/lib/rmh-research/scholar/r-index-store.server';
import { search } from '@/lib/rmh-research/scholar/service.server';
import { orFallback } from '@/lib/errors/settle';
import { sourceUnavailable } from './source-errors.server';

/** Thirty searches a minute per visitor: a cold search asks up to five indexes. */
const SEARCH_LIMIT = { policy: 'read', limit: 30, windowMs: 60_000, prefix: 'research-search' } as const;

/**
 * GET /api/research/search: papers from the joined list of the keyless indexes (or the one index chosen), or
 * researchers from OpenAlex. An identifier in `q` is looked up directly and named in `resolved`. Each `pass` is its own
 * URL, so a partial first answer is never served for a later pass. 503 only when every index asked failed with nothing
 * cached. The same query gives the same answer to everyone.
 */
export const route = apiRoute('/api/research/search', {
  GET: implement(
    searchApi,
    {
      auth: 'none',
      rateLimit: SEARCH_LIMIT,
      query: searchQuery,
      cache: { visibility: 'public', maxAge: 30, sMaxAge: 60, staleWhileRevalidate: 120 },
    },
    async ({ query }) => {
      try {
        const found = await search(query);
        // A researcher the site has measured shows their r-index on the row. The read is not part of the cached
        // search, and a database that does not answer costs only that line.
        if (found.kind === 'authors' && found.results.length) {
          const r = await orFallback(measuredR(found.results.map((p) => p.id)), new Map<string, number>(), { source: 'rmh-research:search-r' });
          return { ...found, results: found.results.map((p) => (r.has(p.id) ? { ...p, r: r.get(p.id) ?? null } : p)) };
        }
        return found;
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
