/** POST /api/worlds/join: the only way to the address of a world, or to hosting it. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { joinWorldBody } from '@/lib/worlds/schema';
import { joinWorldApi } from '@/lib/worlds/worlds.contract';
import { joinWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/join', {
  // While a world changes hands its guests ask once a second.
  POST: implement(
    joinWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-join', limit: 40 },
      body: joinWorldBody,
    },
    ({ userId, body }) => answered(userId, (me) => joinWorld(me, body)),
  ),
});
