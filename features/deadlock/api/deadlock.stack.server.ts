import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockStackApi } from '@features/deadlock/engine/deadlock.contract';
import { getStackOverview } from '@features/deadlock/engine/read.server';

/** GET /api/deadlock/stack: the RMH Stack overview (members, totals, feed, duos, briefing). Public; stored data only. */
export const route = apiRoute('/api/deadlock/stack', {
  GET: implement(deadlockStackApi, { auth: 'none', rateLimit: 'read' }, async () => getStackOverview()),
});
