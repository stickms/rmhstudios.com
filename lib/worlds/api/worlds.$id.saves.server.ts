/** GET /api/worlds/$id/saves: the saves the owner can go back to. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { listSaves } from '@/lib/worlds/saves.server';
import { worldSavesApi } from '@/lib/worlds/worlds.contract';

export const route = apiRoute('/api/worlds/$id/saves', {
  GET: implement(worldSavesApi, { ...worldsCaller, rateLimit: 'read' }, ({ userId, params }) =>
    answered(userId, async (me) => ({ saves: await listSaves(me, params.id ?? '') })),
  ),
});
