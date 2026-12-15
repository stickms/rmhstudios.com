import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockHeroesApi } from '@features/deadlock/engine/deadlock.contract';
import { metaQuery } from '@features/deadlock/engine/meta-query';
import { getHeroBoard } from '@features/deadlock/engine/meta.server';
import { upstream } from '@features/deadlock/engine/respond.server';

/** GET /api/deadlock/heroes: every hero's win rate, pick rate and averages over the parsed games in scope. */
export const route = apiRoute('/api/deadlock/heroes', {
  GET: implement(
    deadlockHeroesApi,
    { auth: 'none', rateLimit: { limit: 60, windowMs: 60_000, prefix: 'deadlock-meta' }, query: metaQuery },
    async ({ query: q }) => {
      const board = await upstream(() => getHeroBoard({ rank: q.rank ?? 'all', window: q.window ?? 'patch' }));
      if (board instanceof Response) return board;
      return Response.json(board, { headers: { 'Cache-Control': 'public, max-age=600' } });
    },
  ),
});
