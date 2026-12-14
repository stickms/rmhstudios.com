import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { sourcesApi } from '@/lib/rmh-research/scholar.contract';
import { budgetLevel } from '@/lib/rmh-research/scholar/net/budget.server';
import { healthSnapshot } from '@/lib/rmh-research/scholar/net/health.server';
import type { SourcesState } from '@/lib/rmh-research/scholar/types';

/**
 * GET /api/research/sources: each source's state today (answering, or resting after failures and until when) and the
 * OpenAlex credit level. Reads the site's own counters only; it never calls a source.
 */
export const route = apiRoute('/api/research/sources', {
  GET: implement(
    sourcesApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 30, sMaxAge: 30, staleWhileRevalidate: 60 },
    },
    async (): Promise<SourcesState> => {
      const [health, budget] = await Promise.all([healthSnapshot(), budgetLevel()]);
      const iso = (ms: number | null) => (ms ? new Date(ms).toISOString() : null);
      return {
        level: budget.level,
        levelUntil: iso(budget.until),
        sources: health.map((h) => ({ id: h.id, state: h.state, until: iso(h.until), lastOkAt: iso(h.lastOkAt) })),
      };
    },
  ),
});
