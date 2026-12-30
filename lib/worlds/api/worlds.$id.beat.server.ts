/** POST /api/worlds/$id/beat: the host is still there. Every 10 seconds. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { beatWorldBody } from '@/lib/worlds/schema';
import { beatWorldApi } from '@/lib/worlds/worlds.contract';
import { beatWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/$id/beat', {
  POST: implement(
    beatWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-beat', limit: 15 },
      body: beatWorldBody,
    },
    ({ userId, params, body }) =>
      answered(userId, async (me) => {
        return { ok: true as const, banned: await beatWorld(me, params.id ?? '', body) };
      }),
  ),
});
