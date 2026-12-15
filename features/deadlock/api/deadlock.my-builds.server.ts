import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockCreateBuildApi, deadlockMyBuildsApi } from '@features/deadlock/engine/deadlock.contract';
import { buildDraftSchema, visibilitySchema } from '@features/deadlock/engine/build-schema';
import { createBuild, linkedAccountId, listMyBuilds, listSavedBuilds } from '@features/deadlock/engine/builds.server';
import { buildCall } from '@features/deadlock/engine/respond.server';

const body = z.object({
  draft: buildDraftSchema,
  visibility: visibilitySchema.optional(),
  source: z.enum(['site', 'advisor']).optional(),
});

/** GET the member's builds, saves and linked Deadlock account; POST a new build. Signed in only. */
export const route = apiRoute('/api/deadlock/my-builds', {
  GET: implement(deadlockMyBuildsApi, { rateLimit: 'read', microCache: false }, async ({ userId }) => {
    const [mine, saved, accountId] = await Promise.all([
      listMyBuilds(userId),
      listSavedBuilds(userId),
      linkedAccountId(userId),
    ]);
    return Response.json({ mine, saved, accountId }, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
  POST: implement(deadlockCreateBuildApi, { rateLimit: 'write', body }, async ({ userId, body: b }) =>
    buildCall(() =>
      createBuild(userId, b.draft, { source: b.source ?? 'site', visibility: b.visibility ?? 'PRIVATE' }),
    ),
  ),
});
