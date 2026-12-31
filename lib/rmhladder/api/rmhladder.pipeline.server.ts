import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { db } from '@/lib/db.server';
import { getPipelineApi, updateApplicationApi } from '@/lib/rmhladder/pipeline.contract';
import { loadPipeline } from '@/lib/rmhladder/pipeline.server';
import { doUpdateApplicationSchema } from '@/lib/rmhladder/server-fn-schemas.server';
import {
  updateApplication,
  type ActionsDb,
  type ApplicationPatch,
} from '@/lib/rmhladder/server/actions';

const actionsDb = db as unknown as ActionsDb;

/** GET /api/rmhladder/pipeline lists the caller's applications; PATCH updates one by job. */
export const route = apiRoute('/api/rmhladder/pipeline', {
  GET: implement(getPipelineApi, { rateLimit: 'read' }, async ({ userId }) => loadPipeline(userId)),

  PATCH: implement(
    updateApplicationApi,
    { rateLimit: 'write', body: doUpdateApplicationSchema },
    async ({ userId, body }) => {
      try {
        // The actions layer's applicationPatchSchema is the authority; the cast here is safe.
        await updateApplication(actionsDb, userId, body.jobId, body.patch as ApplicationPatch);
        return { ok: true as const };
      } catch (err) {
        return { ok: false as const, error: err instanceof Error ? err.message : String(err) };
      }
    },
  ),
});
