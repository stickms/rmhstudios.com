import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockSyncMemberApi } from '@features/deadlock/engine/deadlock.contract';
import { syncMemberNow } from '@features/deadlock/engine/admin.server';
import { accountParam, badAccount, notFound, upstream } from '@features/deadlock/engine/respond.server';

/** POST /api/deadlock/members/$accountId/sync: an admin syncs one member now instead of waiting for the worker. */
export const route = apiRoute('/api/deadlock/members/$accountId/sync', {
  POST: implement(
    deadlockSyncMemberApi,
    { auth: 'admin', rateLimit: { limit: 10, windowMs: 60_000, prefix: 'deadlock-sync' } },
    async ({ params }) => {
      const accountId = accountParam(params.accountId);
      if (!accountId) return badAccount();
      const res = await upstream(() => syncMemberNow(accountId));
      if (res instanceof Response) return res;
      return res ? { ok: true as const, added: res.added } : notFound();
    },
  ),
});
