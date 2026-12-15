import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockStackOrderApi } from '@features/deadlock/engine/deadlock.contract';
import { MAX_STACK, reorderMembers } from '@features/deadlock/engine/admin.server';

const body = z.object({
  accountIds: z.array(z.number().int().positive().max(4294967295)).max(MAX_STACK),
});

/** PUT /api/deadlock/stack/order: an admin sets the order the stack page lists its members in. */
export const route = apiRoute('/api/deadlock/stack/order', {
  PUT: implement(deadlockStackOrderApi, { auth: 'admin', rateLimit: 'write', body }, async ({ body: b }) => {
    await reorderMembers(b.accountIds);
    return { ok: true as const };
  }),
});
