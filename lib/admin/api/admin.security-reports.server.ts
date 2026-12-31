import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { changeAdminSecurityReportApi, listAdminSecurityReportsApi } from '@/lib/security-reports.contract';
import { changeSecurityReport, listSecurityQueue } from '@/lib/security-reports.server';

/** GET ?status= the bug bounty's queue · POST one change to a report. Admin only. */
export const route = apiRoute('/api/admin/security-reports', {
  GET: implement(
    listAdminSecurityReportsApi,
    { auth: 'admin', rateLimit: 'read', query: z.object({ status: z.string().max(40).optional() }) },
    async ({ query }) => listSecurityQueue(query.status ?? 'NEW'),
  ),
  POST: implement(
    changeAdminSecurityReportApi,
    {
      auth: 'admin',
      rateLimit: 'write',
      body: z.object({
        id: z.string().min(1).max(64),
        status: z.string().max(40).optional(),
        adminNotes: z.string().max(4000).optional(),
        delete: z.boolean().optional(),
      }),
    },
    async ({ userId, body }) => {
      const done = await changeSecurityReport(userId, body);
      return done.ok ? { ok: true as const } : Response.json({ error: done.error }, { status: 400 });
    },
  ),
});
