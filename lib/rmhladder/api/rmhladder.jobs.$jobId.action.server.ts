import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { ladderJobActionApi } from '@/lib/rmhladder/jobs.contract';
import { jobActionSchema } from '@/lib/rmhladder/server-fn-schemas.server';
import { trackJob } from '@/lib/rmhladder/server/jobs.server';
import { JobNotFoundError } from '@/lib/rmhladder/own-jobs';

export const route = apiRoute('/api/rmhladder/jobs/$jobId/action', {
  POST: implement(
    ladderJobActionApi,
    { rateLimit: 'write', body: jobActionSchema.pick({ action: true }) },
    async ({ userId, params, body }) => {
      const data = jobActionSchema.safeParse({ jobId: params.jobId, action: body.action });
      if (!data.success) return Response.json({ error: 'Invalid request' }, { status: 400 });
      try {
        return Response.json(await trackJob(userId, data.data.jobId, data.data.action));
      } catch (error) {
        if (error instanceof JobNotFoundError) return Response.json({ error: 'Not found' }, { status: 404 });
        throw error;
      }
    },
  ),
});
