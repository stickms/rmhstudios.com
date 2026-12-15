import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { orFallback } from '@/lib/errors/settle';
import { deadlockLeaderboardApi } from '@features/deadlock/engine/deadlock.contract';
import { LEADERBOARD_REGIONS } from '@features/deadlock/engine/meta';
import { getLeaderboard, getRankShares } from '@features/deadlock/engine/meta.server';
import { upstream } from '@features/deadlock/engine/respond.server';

const query = z.object({
  region: z.enum(LEADERBOARD_REGIONS).optional(),
  hero: z.coerce.number().int().min(1).max(100_000).optional(),
});

/** GET /api/deadlock/leaderboard: a region's top ranked players, with stack members marked, and the rank spread. */
export const route = apiRoute('/api/deadlock/leaderboard', {
  GET: implement(
    deadlockLeaderboardApi,
    { auth: 'none', rateLimit: { limit: 40, windowMs: 60_000, prefix: 'deadlock-leaderboard' }, query },
    async ({ query: q }) => {
      const board = await upstream(() => getLeaderboard(q.region ?? 'NAmerica', q.hero ?? null));
      if (board instanceof Response) return board;
      const ranks = await orFallback(getRankShares(), [], { source: 'deadlock:rank-shares' });
      return Response.json({ ...board, ranks }, { headers: { 'Cache-Control': 'public, max-age=300' } });
    },
  ),
});
