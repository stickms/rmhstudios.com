import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workApi } from '@/lib/rmh-research/scholar.contract';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { idQuery } from '@/lib/rmh-research/scholar/schemas';
import { fullWork } from '@/lib/rmh-research/scholar/service.server';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/work?id=: one paper by OpenAlex id, DOI, PMID, PMCID or arXiv id. 404 when no index knows it; 503
 * when an index that might know it did not answer and no copy is kept.
 */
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
      try {
        const work = await fullWork(query.id);
        if (!work) return Response.json({ error: 'Not found' }, { status: 404 });
        return { work };
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
