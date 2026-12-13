import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { pulseApi } from '@/lib/rmh-research/scholar.contract';
import { pulse } from '@/lib/rmh-research/scholar/openalex.server';
import { windowStart } from '@/lib/rmh-research/scholar/service.server';

/** GET /api/research/pulse: the most cited articles of the last three months, and each field's count. */
export const route = apiRoute('/api/research/pulse', {
  GET: implement(
    pulseApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 1800, sMaxAge: 21600, staleWhileRevalidate: 86400 },
    },
    async () => pulse(windowStart(new Date(), 3)),
  ),
});
