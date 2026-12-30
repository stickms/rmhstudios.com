/** GET /api/worlds: public worlds. POST: a new one. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { createWorldBody, worldsQuery } from '@/lib/worlds/schema';
import { createWorldApi, listWorldsApi } from '@/lib/worlds/worlds.contract';
import { createWorld, listWorlds } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds', {
  GET: implement(listWorldsApi, { ...worldsCaller, rateLimit: 'read', query: worldsQuery }, ({ userId, query }) =>
    answered(userId, (me) => listWorlds(me, query)),
  ),
  POST: implement(
    createWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-create', limit: 5, windowMs: 60 * 60_000 },
      body: createWorldBody,
    },
    ({ userId, body }) => answered(userId, async (me) => ({ world: await createWorld(me, body) })),
  ),
});
