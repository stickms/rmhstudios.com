import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import {
  deadlockDeleteBuildApi,
  deadlockMemberBuildApi,
  deadlockUpdateBuildApi,
} from '@features/deadlock/engine/deadlock.contract';
import { buildDraftSchema, visibilitySchema } from '@features/deadlock/engine/build-schema';
import { deleteBuild, getBuild, updateBuild } from '@features/deadlock/engine/builds.server';
import { buildCall } from '@features/deadlock/engine/respond.server';

const body = z
  .object({ draft: buildDraftSchema.optional(), visibility: visibilitySchema.optional() })
  .refine((b) => b.draft !== undefined || b.visibility !== undefined, { message: 'nothing to change' });

/** One member build: GET for anyone who may read it, PATCH and DELETE for its owner. */
export const route = apiRoute('/api/deadlock/member-builds/$slug', {
  GET: implement(
    deadlockMemberBuildApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ params, userId }) => {
      const build = await buildCall(() => getBuild(params.slug, userId));
      if (build instanceof Response) return build;
      return Response.json(build, { headers: { 'Cache-Control': 'private, no-store' } });
    },
  ),
  PATCH: implement(deadlockUpdateBuildApi, { rateLimit: 'write', body }, async ({ params, userId, body: b }) =>
    buildCall(() =>
      updateBuild(userId, params.slug, {
        ...(b.draft !== undefined && { draft: b.draft }),
        ...(b.visibility !== undefined && { visibility: b.visibility }),
      }),
    ),
  ),
  DELETE: implement(deadlockDeleteBuildApi, { rateLimit: 'write' }, async ({ params, userId }) =>
    buildCall(async () => {
      await deleteBuild(userId, params.slug);
      return { ok: true as const };
    }),
  ),
});
