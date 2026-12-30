/** GET /api/worlds/mine: own worlds, then those one is a member of. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { myWorldsQuery } from '@/lib/worlds/schema';
import { myWorldsApi } from '@/lib/worlds/worlds.contract';
import { myWorlds } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/mine', {
  GET: implement(myWorldsApi, { ...worldsCaller, rateLimit: 'read', query: myWorldsQuery }, ({ userId, query }) =>
    answered(userId, async (me) => ({ worlds: await myWorlds(me, query.game) })),
  ),
});
