import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getTradeComposerApi } from '@/lib/cards/market-pages.contract';
import { tradeComposer } from '@/lib/cards/trade-composer.server';

/** GET /api/games/trades/composer/$id: what an offer to that member is built from; 404 unless they may trade. */
export const route = apiRoute('/api/games/trades/composer/$id', {
  GET: implement(getTradeComposerApi, { rateLimit: 'read' }, async ({ userId, params }) => {
    const composer = await tradeComposer(userId, params.id);
    if (!composer) return Response.json({ error: 'Not found' }, { status: 404 });
    return Response.json(composer, {
      headers: { 'Cache-Control': 'private, no-store' },
    });
  }),
});
