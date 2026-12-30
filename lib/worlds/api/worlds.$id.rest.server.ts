/** POST /api/worlds/$id/rest: the host has gone and nobody took over. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { restWorldBody } from '@/lib/worlds/schema';
import { restWorldApi } from '@/lib/worlds/worlds.contract';
import { restWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/$id/rest', {
  POST: implement(
    restWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-rest', limit: 20 },
      body: restWorldBody,
    },
    ({ userId, params, body }) =>
      answered(userId, async (me) => {
        await restWorld(me, params.id ?? '', body.epoch);
        return { ok: true as const };
      }),
  ),
});
