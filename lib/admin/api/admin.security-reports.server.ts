import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { changeSecurityReportApi, listSecurityReportsApi } from '@/lib/security-reports.contract';
import { changeSecurityReport, securityReportsByStatus } from '@/lib/security-reports-admin.server';

/** GET ?status= — the bug-bounty reports and the count of each status. POST — one change to one report. Admin only. */
export const route = apiRoute('/api/admin/security-reports', {
  GET: implement(
    listSecurityReportsApi,
    { auth: 'admin', rateLimit: 'read', query: z.object({ status: z.string().max(32).default('NEW') }) },
    async ({ query }) => securityReportsByStatus(query.status),
  ),
  POST: implement(
    changeSecurityReportApi,
    {
      auth: 'admin',
      rateLimit: 'write',
      body: z.object({
        id: z.string().min(1).max(64),
        status: z.string().max(32).optional(),
        adminNotes: z.string().optional(),
        delete: z.boolean().optional(),
      }),
    },
    async ({ userId, body }) => {
      const done = await changeSecurityReport(body, userId);
      if (!done.ok) {
        return Response.json({ error: done.error }, { status: done.error === 'Report not found.' ? 404 : 400 });
      }
      return done;
    },
  ),
});
