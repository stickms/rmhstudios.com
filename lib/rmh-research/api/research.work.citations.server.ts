import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workCitationsApi } from '@/lib/rmh-research/scholar.contract';
import { listCitations } from '@/lib/rmh-research/scholar/openalex.server';
import { citationsQuery } from '@/lib/rmh-research/scholar/schemas';

/** GET /api/research/work/citations: the papers that cite a work, or the papers it cites, most cited first. */
export const route = apiRoute('/api/research/work/citations', {
  GET: implement(
    workCitationsApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: citationsQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 21600, staleWhileRevalidate: 86400 },
    },
    async ({ query }) => listCitations(query.id, query.dir, query.page ?? 1),
  ),
});
