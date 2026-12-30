/** DELETE /api/account/apps/$clientId: sign out of one app everywhere, and forget what it was allowed. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { db } from '@/lib/db.server';
import { endConnectedAppApi } from '@/lib/auth/oauth-grants.contract';
import { endGrantsOf } from '@/lib/auth/oauth-grants.server';

export const route = apiRoute('/api/account/apps/$clientId', {
  DELETE: implement(endConnectedAppApi, { rateLimit: 'write', allowBanned: true }, async ({ userId, params }) => {
    await db.$transaction((tx) => endGrantsOf(tx, userId, params.clientId));
    return { ok: true as const };
  }),
});
