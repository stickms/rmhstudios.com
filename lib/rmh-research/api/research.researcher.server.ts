import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { researcherApi } from '@/lib/rmh-research/scholar.contract';
import { getResearcher } from '@/lib/rmh-research/scholar/openalex.server';
import { idQuery } from '@/lib/rmh-research/scholar/schemas';

/** GET /api/research/researcher?id=: one researcher by OpenAlex author id or ORCID. */
export const route = apiRoute('/api/research/researcher', {
  GET: implement(
    researcherApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: idQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 21600, staleWhileRevalidate: 86400 },
    },
    async ({ query }) => {
      const researcher = await getResearcher(query.id);
      if (!researcher) return Response.json({ error: 'Not found' }, { status: 404 });
      return { researcher };
    },
  ),
});
