import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { ladderJobApi } from '@/lib/rmhladder/jobs.contract';
import { jobIdSchema } from '@/lib/rmhladder/server-fn-schemas.server';
import { readJob } from '@/lib/rmhladder/server/jobs.server';
import { listInterviewReports } from '@/lib/rmhladder/community.server';

export const route = apiRoute('/api/rmhladder/jobs/$jobId', {
  GET: implement(ladderJobApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId, params }) => {
    const data = jobIdSchema.safeParse(params);
    const job = data.success ? await readJob(userId, data.data.jobId) : null;
    if (!job) return Response.json({ error: 'Not found' }, { status: 404 });
    // The page draws its interview reports with it: the same public list as /api/rmhladder/interview-reports.
    const companyId = !job.ownerId ? (job.company as { id?: string } | null)?.id : undefined;
    const reports = companyId ? await listInterviewReports(companyId) : null;
    return Response.json({ job, isAuthenticated: Boolean(userId), reports });
  }),
});
