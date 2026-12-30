/** GET /api/worlds/code/$code: what an invite opens. Also for the invite page of somebody not signed in. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refuse, WorldRefusal, worldsCaller } from '@/lib/worlds/auth.server';
import { CODE_LOOKUPS } from '@/lib/worlds/preview.server';
import { worldByCodeApi } from '@/lib/worlds/worlds.contract';
import { worldByCode } from '@/lib/worlds/worlds.server';

export const route = apiRoute('/api/worlds/code/$code', {
  GET: implement(
    worldByCodeApi,
    { ...worldsCaller, rateLimit: CODE_LOOKUPS },
    async ({ userId, params }) => {
      try {
        return { world: await worldByCode(userId, params.code ?? '') };
      } catch (error) {
        if (error instanceof WorldRefusal) return refuse(error.code);
        throw error;
      }
    },
  ),
});
