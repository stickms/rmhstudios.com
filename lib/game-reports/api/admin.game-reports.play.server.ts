import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { readGamePlay } from '@/lib/game-reports/game-reports.contract';
import { readPlayStats } from '@/lib/game-reports/play.server';
import { gameReportsQuery } from '@/lib/game-reports/schema';

/** GET /api/admin/game-reports/play?version= — the daily sums, added up. */
export const route = apiRoute('/api/admin/game-reports/play', {
  GET: implement(
    readGamePlay,
    { auth: 'admin', rateLimit: 'read', query: gameReportsQuery },
    ({ query }) => readPlayStats(query.version),
  ),
});
