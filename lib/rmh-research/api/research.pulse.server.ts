import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { pulseApi } from '@/lib/rmh-research/scholar.contract';
import { pulseSWR } from '@/lib/rmh-research/scholar/lists.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { sourceUnavailable } from './source-errors.server';

/** GET /api/research/pulse: the most cited articles of the last three months, and each field's count. */
export const route = apiRoute('/api/research/pulse', {
  GET: implement(
    pulseApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 600, sMaxAge: 1800, staleWhileRevalidate: 3600 },
    },
    async () => {
      try {
        return await pulseSWR();
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
