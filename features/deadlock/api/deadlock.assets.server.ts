import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockAssetsApi } from '@features/deadlock/engine/deadlock.contract';
import { getAssets } from '@features/deadlock/engine/assets.server';

/** GET /api/deadlock/assets: hero, rank and item names and (proxied) pictures. Public; changes with game patches. */
export const route = apiRoute('/api/deadlock/assets', {
  GET: implement(deadlockAssetsApi, { auth: 'none', rateLimit: 'read' }, async () => {
    const assets = await getAssets();
    return Response.json(assets, { headers: { 'Cache-Control': 'public, max-age=3600' } });
  }),
});
