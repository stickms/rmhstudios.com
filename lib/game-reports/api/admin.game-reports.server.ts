import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { listGameReports, resolveGameReport } from '@/lib/game-reports/game-reports.contract';
import { listReportGroups, setReportResolved } from '@/lib/game-reports/reports.server';
import { gameReportsQuery, resolveGameReportBody } from '@/lib/game-reports/schema';

/**
 * GET   /api/admin/game-reports?version= — the crash groups, newest activity first.
 * PATCH /api/admin/game-reports — mark a group resolved / reopened.
 */
export const route = apiRoute('/api/admin/game-reports', {
  GET: implement(
    listGameReports,
    { auth: 'admin', rateLimit: 'read', query: gameReportsQuery },
    ({ query }) => listReportGroups(query.version),
  ),
  PATCH: implement(
    resolveGameReport,
    { auth: 'admin', rateLimit: 'write', body: resolveGameReportBody },
    async ({ body }) =>
      (await setReportResolved(body.id, body.resolved))
        ? { ok: true }
        : Response.json({ error: 'Not found' }, { status: 404 }),
  ),
});
