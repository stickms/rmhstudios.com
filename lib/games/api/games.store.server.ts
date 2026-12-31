import { CACHE_POLICY } from '@/lib/api/cache-policies';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getStoreFrontApi } from '@/lib/games/store.contract';
import { getStore } from '@/lib/games/store.server';

/** GET /api/games/store — the Store's front, search and tags (app/routes/games/store.tsx), for the Rust page. Public. */
export const route = apiRoute('/api/games/store', {
  GET: implement(getStoreFrontApi, { auth: 'none', rateLimit: 'read', cache: CACHE_POLICY.liveList }, async ({ request }) => {
    const query = new URL(request.url).searchParams;
    // As the route's `validateSearch` cuts them.
    const tag = query.get('tag')?.trim().slice(0, 40) || undefined;
    const q = query.get('q')?.trim().slice(0, 80) || undefined;
    return Response.json(await getStore({ tag, q }));
  }),
});
