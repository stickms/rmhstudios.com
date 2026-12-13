import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { searchApi } from '@/lib/rmh-research/scholar.contract';
import { searchQuery } from '@/lib/rmh-research/scholar/schemas';
import { search } from '@/lib/rmh-research/scholar/service.server';

/**
 * GET /api/research/search: papers or researchers from OpenAlex (any field) or PubMed (biomedicine). An identifier
 * in `q` is looked up directly and named in `resolved`. The same query gives the same answer to everyone.
 */
export const route = apiRoute('/api/research/search', {
  GET: implement(
    searchApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: searchQuery,
      cache: { visibility: 'public', maxAge: 300, sMaxAge: 900, staleWhileRevalidate: 3600 },
    },
    async ({ query }) => search(query),
  ),
});
