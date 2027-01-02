import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { sendGameReport } from '@/lib/game-reports/game-reports.contract';
import { tooMany } from '@/lib/game-reports/limit.server';
import { recordGameReport } from '@/lib/game-reports/reports.server';
import { gameReportBody, MAX_REPORT_BYTES } from '@/lib/game-reports/schema';

/** POST /api/game/reports — an anonymous crash report from Industrial Messiah (docs/game-reports.md). */
export const route = apiRoute('/api/game/reports', {
  POST: implement(
    sendGameReport,
    { auth: 'none', maxBodyBytes: MAX_REPORT_BYTES, body: gameReportBody },
    async ({ request, body }) => {
      const limited = tooMany(request, 'game-report', 10);
      if (limited) return limited;
      await recordGameReport(body);
      return new Response(null, { status: 204 });
    },
  ),
});
