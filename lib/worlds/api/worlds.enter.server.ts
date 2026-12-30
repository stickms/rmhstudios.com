/** POST /api/worlds/enter: become a member from the website, with the code and password. Answers no address. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { enterWorldBody } from '@/lib/worlds/schema';
import { enterWorldApi } from '@/lib/worlds/worlds.contract';
import { enterWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/enter', {
  POST: implement(
    enterWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-enter', limit: 10 },
      body: enterWorldBody,
    },
    ({ userId, body }) => answered(userId, async (me) => ({ world: await enterWorld(me, body) })),
  ),
});
