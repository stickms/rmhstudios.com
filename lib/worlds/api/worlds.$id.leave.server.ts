/** POST /api/worlds/$id/leave: the world goes from the caller's list. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { leaveWorldApi } from '@/lib/worlds/worlds.contract';
import { leaveWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/$id/leave', {
  POST: implement(
    leaveWorldApi,
    { ...worldsCaller, rateLimit: { policy: 'write', scope: 'user', prefix: 'world-leave', limit: 20 } },
    ({ userId, params }) =>
      answered(userId, async (me) => {
        await leaveWorld(me, params.id ?? '');
        return { ok: true as const };
      }),
  ),
});
