import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getWatchPeriodApi } from '@/lib/sohumtracker/activity.contract';
import { getPeriodSnapshot } from '@/lib/sohumtracker/activity.server';
import { describePeriod } from '@/lib/sohumtracker/describe';

/** GET /api/sohumtracker/period?kind=week|month&key= — the week and month pages. 404 for a span that does not exist. */
export const route = apiRoute('/api/sohumtracker/period', {
  GET: implement(
    getWatchPeriodApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 5, staleWhileRevalidate: 30 },
      // Each kind's key is checked as its route checks it (`/sohumtracker/week/$week`, `/month/$month`).
      query: z
        .object({ kind: z.enum(['week', 'month']), key: z.string().max(8) })
        .refine(
          ({ kind, key }) => (kind === 'week' ? /^\d{4}-W\d{2}$/ : /^\d{4}-\d{2}$/).test(key),
          'expected YYYY-Www or YYYY-MM',
        ),
    },
    async ({ query }) => {
      const snapshot = await getPeriodSnapshot(query.kind, query.key);
      if (!snapshot) return Response.json({ error: 'No such period' }, { status: 404 });
      const { periodKey, days, totals, summary, prevKey, nextKey } = snapshot;
      return {
        periodKey,
        days,
        totals,
        summary,
        prevKey,
        nextKey,
        description: describePeriod(query.kind, periodKey, totals, summary),
      };
    },
  ),
});
