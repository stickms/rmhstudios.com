import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { listTradesApi } from '@/lib/cards/steam.contract';
import { listTrades } from '@/lib/cards/trades.server';

/** GET /api/games/trades — the caller's own offers: incoming, outgoing and recent history. */
export const route = apiRoute('/api/games/trades', {
  GET: implement(listTradesApi, { rateLimit: 'read' }, async ({ userId }) =>
    Response.json(await listTrades(userId), { headers: { 'Cache-Control': 'private, no-store' } }),
  ),
});
import { getTradesApi } from '@/lib/cards/market-pages.contract';

/** GET /api/games/trades: the caller's own offers. */
  GET: implement(getTradesApi, { rateLimit: 'read' }, async ({ userId }) =>
    Response.json(await listTrades(userId), {
      headers: { 'Cache-Control': 'private, no-store' },
    }),
  ),
});
