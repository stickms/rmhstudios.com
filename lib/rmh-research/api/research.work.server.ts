import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workApi } from '@/lib/rmh-research/scholar.contract';
import { idQuery } from '@/lib/rmh-research/scholar/schemas';
import { fullWork } from '@/lib/rmh-research/scholar/service.server';

/** GET /api/research/work?id=: one paper by OpenAlex id, DOI, PMID, PMCID or arXiv id. */
export const route = apiRoute('/api/research/work', {
  GET: implement(
    workApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: idQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 21600, staleWhileRevalidate: 86400 },
    },
    async ({ query }) => {
      const work = await fullWork(query.id);
      if (!work) return Response.json({ error: 'Not found' }, { status: 404 });
      return { work };
    },
  ),
});
