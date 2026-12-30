/** GET /api/account/apps: the games and apps signed in with this account. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { listConnectedAppsApi } from '@/lib/auth/oauth-grants.contract';
import { listConnectedApps } from '@/lib/auth/oauth-grants.server';

export const route = apiRoute('/api/account/apps', {
  GET: implement(listConnectedAppsApi, { rateLimit: 'read' }, async ({ userId }) => ({
    apps: await listConnectedApps(userId),
  })),
});
