import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { cardMarketApi } from '@/lib/cards/steam.contract';
import { getMarket } from '@/lib/listings/card.server';

/** GET /api/games/market — every card on sale, grouped per card; signed in, also the caller's listings and coins. */
export const route = apiRoute('/api/games/market', {
  GET: implement(cardMarketApi, { auth: 'optional', rateLimit: 'read' }, async ({ session }) =>
    Response.json(await getMarket(session?.user.id ?? null), { headers: { 'Cache-Control': 'private, no-store' } }),
  ),
});
