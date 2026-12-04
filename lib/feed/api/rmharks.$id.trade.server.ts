import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { readTradeCard } from '@/lib/exchange/trade-share.server';

/** GET /api/rmharks/:id/trade — the trade card attached to a post, when the viewer may read the post. */
export const route = apiRoute('/api/rmharks/$id/trade', {
  GET: defineHandler({ auth: 'optional' }, async ({ userId, params }) => {
    const card = await readTradeCard({ postId: params.id }, userId);
    if (!card) return Response.json({ error: 'Not found' }, { status: 404 });
    const { post: _post, ...body } = card;
    return Response.json(body, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
});
