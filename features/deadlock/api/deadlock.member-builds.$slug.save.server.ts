import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockSaveBuildApi } from '@features/deadlock/engine/deadlock.contract';
import { toggleSave } from '@features/deadlock/engine/builds.server';
import { buildCall } from '@features/deadlock/engine/respond.server';

/** POST: save someone's build to the member's list, or take it off again. */
export const route = apiRoute('/api/deadlock/member-builds/$slug/save', {
  POST: implement(deadlockSaveBuildApi, { rateLimit: 'write' }, async ({ params, userId }) =>
    buildCall(() => toggleSave(userId, params.slug)),
  ),
});
