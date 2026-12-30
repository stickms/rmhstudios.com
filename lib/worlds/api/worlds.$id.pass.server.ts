/** POST /api/worlds/$id/pass: the host names who takes over. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { passWorldBody } from '@/lib/worlds/schema';
import { passWorldApi } from '@/lib/worlds/worlds.contract';
import { passWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/$id/pass', {
  POST: implement(
    passWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-pass', limit: 20 },
      body: passWorldBody,
    },
    ({ userId, params, body }) =>
      answered(userId, async (me) => {
        await passWorld(me, params.id ?? '', body);
        return { ok: true as const };
      }),
  ),
});
