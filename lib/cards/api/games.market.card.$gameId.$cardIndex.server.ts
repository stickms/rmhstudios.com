import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { z } from 'zod';
import { getCardMarketApi } from '@/lib/cards/market-pages.contract';
import { getCardMarket } from '@/lib/listings/card.server';

/** GET /api/games/market/card/$gameId/$cardIndex: one card's market; 404 for a card that does not exist. */
export const route = apiRoute('/api/games/market/card/$gameId/$cardIndex', {
  GET: implement(
    getCardMarketApi,
    {
      auth: 'optional',
      rateLimit: 'read',
      query: z.object({ foil: z.string().optional() }),
    },
    async ({ userId, params, query }) => {
      const page = await getCardMarket(userId ?? null, {
        gameId: params.gameId,
        cardIndex: Number(params.cardIndex),
        foil: query.foil === 'true' || query.foil === '1',
      });
      if (!page) return Response.json({ error: 'Not found' }, { status: 404 });
      return Response.json(page, {
        headers: { 'Cache-Control': 'private, no-store' },
      });
    },
  ),
});
