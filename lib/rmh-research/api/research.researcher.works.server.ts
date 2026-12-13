import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { researcherWorksApi } from '@/lib/rmh-research/scholar.contract';
import { listAuthorWorks } from '@/lib/rmh-research/scholar/openalex.server';
import { researcherWorksQuery } from '@/lib/rmh-research/scholar/schemas';

/** GET /api/research/researcher/works: a researcher's papers, most cited or newest first. */
export const route = apiRoute('/api/research/researcher/works', {
  GET: implement(
    researcherWorksApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: researcherWorksQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 21600, staleWhileRevalidate: 86400 },
    },
    async ({ query }) => listAuthorWorks(query.id, query.page ?? 1, query.sort ?? 'cited'),
  ),
});
