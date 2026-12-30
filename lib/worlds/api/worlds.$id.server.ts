/** PATCH /api/worlds/$id: the owner changes name, list, password or code. DELETE: the owner, or an admin, ends it. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { logAdminAction } from '@/lib/admin-audit.server';
import { db } from '@/lib/db.server';
import { WorldRefusal } from '@/lib/worlds/auth.server';
import { deleteWorld } from '@/lib/worlds/saves.server';
import { changeWorldBody } from '@/lib/worlds/schema';
import { changeWorldApi, deleteWorldApi } from '@/lib/worlds/worlds.contract';
import { changeWorld } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/$id', {
  PATCH: implement(
    changeWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-change', limit: 20 },
      body: changeWorldBody,
    },
    ({ userId, params, body }) =>
      answered(userId, async (me) => ({ world: await changeWorld(me, params.id ?? '', body) })),
  ),
  DELETE: implement(
    deleteWorldApi,
    { ...worldsCaller, rateLimit: { policy: 'write', scope: 'user', prefix: 'world-change', limit: 20 } },
    ({ userId, isAdmin, params }) =>
      answered(userId, async (me) => {
        const id = params.id ?? '';
        const world = await db.hostedWorld.findUnique({ where: { id }, select: { ownerId: true, name: true } });
        if (!world || (world.ownerId !== me && !isAdmin)) throw new WorldRefusal('not_found');
        await deleteWorld(id);
        if (world.ownerId !== me)
          await logAdminAction(me, 'world.delete', { targetType: 'world', targetId: id, detail: world.name });
        return { ok: true as const };
      }),
  ),
});
