import { CACHE_POLICY } from '@/lib/api/cache-policies';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { homeUpdatesApi } from '@/lib/home-updates.contract';
import { getHomeUpdates } from '@/lib/home-updates.server';

/** GET /api/home/updates — the "What's new" card's items, the same for every visitor. */
export const route = apiRoute('/api/home/updates', {
  GET: implement(homeUpdatesApi, { auth: 'none', rateLimit: 'read', cache: CACHE_POLICY.liveList, microCache: false }, () =>
    getHomeUpdates(),
  ),
});
