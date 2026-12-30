/** POST /api/worlds/$id/restore: the owner goes back to an older save. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { restoreSave } from '@/lib/worlds/saves.server';
import { restoreWorldBody } from '@/lib/worlds/schema';
import { restoreWorldApi } from '@/lib/worlds/worlds.contract';

export const route = apiRoute('/api/worlds/$id/restore', {
  POST: implement(
    restoreWorldApi,
    {
      ...worldsCaller,
      rateLimit: { policy: 'write', scope: 'user', prefix: 'world-restore', limit: 5 },
      body: restoreWorldBody,
    },
    ({ userId, params, body }) =>
      answered(userId, async (me) => {
        await restoreSave(me, params.id ?? '', body.saveId);
        return { ok: true as const };
      }),
  ),
});
