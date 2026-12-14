import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { researcherWorksApi } from '@/lib/rmh-research/scholar.contract';
import { researcherWorks } from '@/lib/rmh-research/scholar/lists.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { researcherWorksQuery } from '@/lib/rmh-research/scholar/schemas';
import { sourceUnavailable } from './source-errors.server';

/** GET /api/research/researcher/works: a researcher's papers, most cited or newest first (or their top ten, `mode`). */
export const route = apiRoute('/api/research/researcher/works', {
  GET: implement(
    researcherWorksApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: researcherWorksQuery,
      cache: { visibility: 'public', maxAge: 600, sMaxAge: 1800, staleWhileRevalidate: 3600 },
    },
    async ({ query }) => {
      try {
        return await researcherWorks(query.id, query.page ?? 1, query.sort ?? 'cited');
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
