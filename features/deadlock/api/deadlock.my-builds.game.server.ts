import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockGameBuildsApi } from '@features/deadlock/engine/deadlock.contract';
import { listGameBuildsOf } from '@features/deadlock/engine/builds.server';
import { upstream } from '@features/deadlock/engine/respond.server';

/** GET /api/deadlock/my-builds/game: the builds the member published in the game, through a linked Steam sign-in. */
export const route = apiRoute('/api/deadlock/my-builds/game', {
  GET: implement(
    deadlockGameBuildsApi,
    { rateLimit: { limit: 20, windowMs: 60_000, prefix: 'deadlock-game-builds' }, microCache: false },
    async ({ userId }) => {
      const out = await upstream(() => listGameBuildsOf(userId));
      if (out instanceof Response) return out;
      return Response.json(out, { headers: { 'Cache-Control': 'private, no-store' } });
    },
  ),
});
