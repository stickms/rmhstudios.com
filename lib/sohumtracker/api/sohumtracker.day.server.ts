import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getWatchDayApi } from '@/lib/sohumtracker/activity.contract';
import { getDaySnapshot } from '@/lib/sohumtracker/activity.server';
import { describeDay } from '@/lib/sohumtracker/describe';

/** GET /api/sohumtracker/day?date=YYYY-MM-DD — `/sohumtracker/<date>`. 404 for a date that cannot exist yet. */
export const route = apiRoute('/api/sohumtracker/day', {
  GET: implement(
    getWatchDayApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 5, staleWhileRevalidate: 30 },
      query: z.object({
        date: z
          .string()
          .regex(/^\d{4}-\d{2}-\d{2}$/, 'expected YYYY-MM-DD')
          .max(10),
      }),
    },
    async ({ query }) => {
      const snapshot = await getDaySnapshot(query.date);
      if (!snapshot) return Response.json({ error: 'No such day' }, { status: 404 });
      const { day, week, month, prevKey, nextKey } = snapshot;
      return { day, week, month, prevKey, nextKey, description: describeDay(day) };
    },
  ),
});
