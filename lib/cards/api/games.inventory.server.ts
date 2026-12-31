import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getInventoryApi } from '@/lib/cards/market-pages.contract';
import { getInventory } from '@/lib/cards/inventory.server';

/** GET /api/games/inventory: the caller's own cards, badges, gems and coins. */
export const route = apiRoute('/api/games/inventory', {
  GET: implement(getInventoryApi, { rateLimit: 'read' }, async ({ userId }) =>
    Response.json(await getInventory(userId), {
      headers: { 'Cache-Control': 'private, no-store' },
    }),
  ),
});
