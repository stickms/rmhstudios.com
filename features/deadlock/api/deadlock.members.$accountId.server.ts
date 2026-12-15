import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockRemoveMemberApi, deadlockUpdateMemberApi } from '@features/deadlock/engine/deadlock.contract';
import { removeMember, renameMember } from '@features/deadlock/engine/admin.server';
import { accountParam, badAccount, notFound } from '@features/deadlock/engine/respond.server';

const body = z.object({ displayName: z.string().trim().max(48).nullable() });

/** PATCH (rename) and DELETE (take off the stack, history kept) one RMH Stack member. Admins only. */
export const route = apiRoute('/api/deadlock/members/$accountId', {
  PATCH: implement(
    deadlockUpdateMemberApi,
    { auth: 'admin', rateLimit: 'write', body },
    async ({ params, body: b }) => {
      const accountId = accountParam(params.accountId);
      if (!accountId) return badAccount();
      const ok = await renameMember(accountId, b.displayName || null);
      return ok ? { ok: true as const } : notFound();
    },
  ),
  DELETE: implement(deadlockRemoveMemberApi, { auth: 'admin', rateLimit: 'write' }, async ({ params }) => {
    const accountId = accountParam(params.accountId);
    if (!accountId) return badAccount();
    return (await removeMember(accountId)) ? { ok: true as const } : notFound();
  }),
});
