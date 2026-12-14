import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workTimeApi } from '@/lib/rmh-research/scholar.contract';
import { workTime } from '@/lib/rmh-research/scholar/lists.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { idQuery } from '@/lib/rmh-research/scholar/schemas';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/work/time: the works that cite a paper and the works it cites, per publication year. Two list
 * calls on a cold cache (2 credits, the page lane), then kept 24 hours; refused by the gate, it answers `uncounted`.
 */
export const route = apiRoute('/api/research/work/time', {
  GET: implement(
    workTimeApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: idQuery,
      cache: { visibility: 'public', maxAge: 600, sMaxAge: 1800, staleWhileRevalidate: 3600 },
    },
    async ({ query }) => {
      try {
        return await workTime(query.id);
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
