import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getMarketApi } from '@/lib/cards/market-pages.contract';
import { getMarket } from '@/lib/listings/card.server';

/** GET /api/games/market: everything on sale, and the caller's own listings and balance when signed in. */
export const route = apiRoute('/api/games/market', {
  GET: implement(getMarketApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId }) =>
    Response.json(await getMarket(userId ?? null), {
      headers: { 'Cache-Control': 'private, no-store' },
    }),
  ),
});
