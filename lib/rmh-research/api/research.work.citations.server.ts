import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workCitationsApi } from '@/lib/rmh-research/scholar.contract';
import { workCitations } from '@/lib/rmh-research/scholar/lists.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { citationsQuery } from '@/lib/rmh-research/scholar/schemas';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/work/citations: the papers that cite a work, or the papers it cites, most cited first. A record
 * OpenAlex does not know has empty lists; with the credit gate closed and no copy kept, the ten most cited (`mode`).
 */
export const route = apiRoute('/api/research/work/citations', {
  GET: implement(
    workCitationsApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: citationsQuery,
      cache: { visibility: 'public', maxAge: 600, sMaxAge: 1800, staleWhileRevalidate: 3600 },
    },
    async ({ query }) => {
      try {
        return await workCitations(query.id, query.dir, query.page ?? 1);
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
