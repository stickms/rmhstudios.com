/** POST /api/worlds/$id/ban: the owner shuts somebody out, or lets them back in. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { banWorldBody } from '@/lib/worlds/schema';
import { banFromWorldApi } from '@/lib/worlds/worlds.contract';
import { banFromWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/$id/ban', {
  POST: implement(
    banFromWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-ban', limit: 20 },
      body: banWorldBody,
    },
    ({ userId, params, body }) =>
      answered(userId, async (me) => {
        await banFromWorld(me, params.id ?? '', body);
        return { ok: true as const };
      }),
  ),
});
