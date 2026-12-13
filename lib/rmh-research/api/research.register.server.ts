import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { registerApi } from '@/lib/rmh-research/scholar.contract';
import { listRegister } from '@/lib/rmh-research/scholar/r-index-store.server';
import { registerQuery } from '@/lib/rmh-research/scholar/schemas';

/**
 * GET /api/research/register: every researcher the site has measured, highest r-index first. A finished run adds a
 * row, so the response micro-cache is off and the public cache is a minute.
 */
export const route = apiRoute('/api/research/register', {
  GET: implement(
    registerApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: registerQuery,
      microCache: false,
      cache: { visibility: 'public', maxAge: 60, sMaxAge: 60, staleWhileRevalidate: 300 },
    },
    async ({ query }) => listRegister({ field: query.field, page: query.page ?? 1, perPage: 25 }),
  ),
});
