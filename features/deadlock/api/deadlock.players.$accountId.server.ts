import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockPlayerApi } from '@features/deadlock/engine/deadlock.contract';
import { getPlayerReport } from '@features/deadlock/engine/read.server';
import { accountParam, badAccount, notFound, upstream } from '@features/deadlock/engine/respond.server';

/**
 * GET /api/deadlock/players/$accountId: one player's report. A stack member is read from the stored lines; any other
 * account is read live from the community API (cached ten minutes, never stored).
 */
export const route = apiRoute('/api/deadlock/players/$accountId', {
  GET: implement(
    deadlockPlayerApi,
    { auth: 'none', rateLimit: { limit: 40, windowMs: 60_000, prefix: 'deadlock-player' } },
    async ({ params }) => {
      const accountId = accountParam(params.accountId);
      if (!accountId) return badAccount();
      const report = await upstream(() => getPlayerReport(accountId));
      if (report instanceof Response) return report;
      return report ?? notFound();
    },
  ),
});
