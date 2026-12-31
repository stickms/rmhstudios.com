import { apiRoute } from '@/lib/api/route.server';
import { notFound } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { readTradePage } from '@/lib/exchange/trade-share.server';
import { tradePageApi } from '@/lib/exchange/trade-share.contract';

/** GET /api/rmexchange/trade/$id — the card of a shared trade, for whoever may read its post. */
export const route = apiRoute('/api/rmexchange/trade/$id', {
  GET: implement(tradePageApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId, params }) => {
    const found = await readTradePage(params.id, userId);
    if (!found) return notFound('Trade not found');
    return Response.json(found, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
});
