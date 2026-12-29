import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getStoreMembershipApi } from '@/lib/listings/store.contract';
import { getUserTier } from '@/lib/entitlements';

/** GET /api/store/membership: the plan the viewer is on, for the Store's Membership tab; null when signed out. */
export const route = apiRoute('/api/store/membership', {
  GET: implement(getStoreMembershipApi, { auth: 'optional' }, async ({ session }) =>
    Response.json(
      { tier: session ? await getUserTier(session.user.id) : null },
      { headers: { 'Cache-Control': 'private, no-store' } },
    ),
  ),
});
