import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockRemoveMemberApi, deadlockUpdateMemberApi } from '@features/deadlock/engine/deadlock.contract';
import { removeMember, updateMember } from '@features/deadlock/engine/admin.server';
import { accountParam, badAccount, notFound } from '@features/deadlock/engine/respond.server';

const body = z
  .object({
    displayName: z.string().trim().max(48).nullable().optional(),
    nickname: z.string().trim().max(32).nullable().optional(),
    bio: z.string().trim().max(240).nullable().optional(),
  })
  .refine((b) => b.displayName !== undefined || b.nickname !== undefined || b.bio !== undefined, {
    message: 'nothing to change',
  });

/** PATCH (name, callsign, bio) and DELETE (take off the stack, history kept) one RMH Stack member. Admins only. */
export const route = apiRoute('/api/deadlock/members/$accountId', {
  PATCH: implement(
    deadlockUpdateMemberApi,
    { auth: 'admin', rateLimit: 'write', body },
    async ({ params, body: b }) => {
      const accountId = accountParam(params.accountId);
      if (!accountId) return badAccount();
      const ok = await updateMember(accountId, {
        ...(b.displayName !== undefined && { displayName: b.displayName }),
        ...(b.nickname !== undefined && { nickname: b.nickname }),
        ...(b.bio !== undefined && { bio: b.bio }),
      });
      return ok ? { ok: true as const } : notFound();
    },
  ),
  DELETE: implement(deadlockRemoveMemberApi, { auth: 'admin', rateLimit: 'write' }, async ({ params }) => {
    const accountId = accountParam(params.accountId);
    if (!accountId) return badAccount();
    return (await removeMember(accountId)) ? { ok: true as const } : notFound();
  }),
});
