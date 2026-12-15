import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { deadlockAddMemberApi } from '@features/deadlock/engine/deadlock.contract';
import { addMember } from '@features/deadlock/engine/admin.server';

const body = z.object({
  account: z.string().trim().min(1).max(200),
  displayName: z.string().trim().max(48).optional(),
});

/** POST /api/deadlock/members: an admin adds an account to the RMH Stack; its first sync runs before the reply. */
export const route = apiRoute('/api/deadlock/members', {
  POST: implement(deadlockAddMemberApi, { auth: 'admin', rateLimit: 'write', body }, async ({ body: b, userId }) => {
    const res = await addMember(b.account, b.displayName || null, userId);
    if (res.ok) return { ok: true as const, accountId: res.accountId, added: res.added };
    const code =
      res.reason === 'exists'
        ? 'DEADLOCK_ALREADY_TRACKED'
        : res.reason === 'full'
          ? 'DEADLOCK_STACK_FULL'
          : 'DEADLOCK_ACCOUNT_UNREADABLE';
    return Response.json(refusalBody(code), { status: res.reason === 'unreadable' ? 400 : 409 });
  }),
});
