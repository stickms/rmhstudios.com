import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockForkBuildApi } from '@features/deadlock/engine/deadlock.contract';
import { forkBuild } from '@features/deadlock/engine/builds.server';
import { buildCall } from '@features/deadlock/engine/respond.server';

/** POST: a private copy of a build the member can read, to change as their own. */
export const route = apiRoute('/api/deadlock/member-builds/$slug/fork', {
  POST: implement(deadlockForkBuildApi, { rateLimit: 'write' }, async ({ params, userId }) =>
    buildCall(() => forkBuild(userId, params.slug)),
  ),
});
