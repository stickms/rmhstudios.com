import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockMatchApi } from '@features/deadlock/engine/deadlock.contract';
import { getMatchBoard } from '@features/deadlock/engine/read.server';
import { notFound, upstream } from '@features/deadlock/engine/respond.server';

/** GET /api/deadlock/matches/$matchId: the full scoreboard of one match, from its metadata (cached a day). */
export const route = apiRoute('/api/deadlock/matches/$matchId', {
  GET: implement(
    deadlockMatchApi,
    { auth: 'none', rateLimit: { limit: 30, windowMs: 60_000, prefix: 'deadlock-match' } },
    async ({ params }) => {
      if (!/^\d{1,12}$/.test(params.matchId)) return notFound();
      const board = await upstream(() => getMatchBoard(Number(params.matchId)));
      if (board instanceof Response) return board;
      return board ?? notFound();
    },
  ),
});
