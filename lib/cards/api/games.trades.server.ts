import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getTradesApi } from '@/lib/cards/market-pages.contract';
import { listTrades } from '@/lib/cards/trades.server';

/** GET /api/games/trades: the caller's own offers. */
export const route = apiRoute('/api/games/trades', {
  GET: implement(getTradesApi, { rateLimit: 'read' }, async ({ userId }) =>
    Response.json(await listTrades(userId), {
      headers: { 'Cache-Control': 'private, no-store' },
    }),
  ),
});
