import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getMedSchoolFlowsApi } from '@features/medschools/medschools.contract';
import { flowsQuery } from './read-schemas';
import { getSchoolFlows } from './read.server';

/**
 * GET /api/medschools/schools/$slug/flows: anonymous; school-to-school shares and weekly counts of Admit.org members
 * who reported an interview, each only for 4 or more distinct members. No person key or row leaves the loader, so the
 * body never depends on the viewer and a shared cache may keep it.
 */
export const route = apiRoute('/api/medschools/schools/$slug/flows', {
  GET: implement(
    getMedSchoolFlowsApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: flowsQuery,
      cache: { visibility: 'public', maxAge: 60, sMaxAge: 300, staleWhileRevalidate: 600 },
    },
    async ({ params, query }) => {
      const res = await getSchoolFlows(params.slug ?? '', query);
      return res ?? Response.json({ error: 'Not found' }, { status: 404 });
    },
  ),
});
