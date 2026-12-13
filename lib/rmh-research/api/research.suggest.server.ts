import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { suggestApi } from '@/lib/rmh-research/scholar.contract';
import { suggest } from '@/lib/rmh-research/scholar/openalex.server';
import { suggestQuery } from '@/lib/rmh-research/scholar/schemas';

/** GET /api/research/suggest?q=: type-ahead over papers and researchers. */
export const route = apiRoute('/api/research/suggest', {
  GET: implement(
    suggestApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: suggestQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 3600, staleWhileRevalidate: 86400 },
    },
    async ({ query }) => ({ suggestions: await suggest(query.q) }),
  ),
});
