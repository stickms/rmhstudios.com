import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { readTradeCard } from '@/lib/exchange/trade-share.server';
import { renderTradeCard } from '@/lib/og/trade-card.server';

/**
 * GET /api/og/rmexchange-trade/$id — a shared trade's link-preview card as a PNG.
 *
 * Read as nobody: the card exists only while its post is readable by a stranger (public, not deleted, expired, paid or
 * in a private community) and carries no content warning, the rule every post card follows
 * (`lib/og/post-visibility.ts`). Anything else is a 404, so deleting the post takes the card down. Ten minutes of cache,
 * not immutable, for the same reason.
 */
export const route = apiRoute('/api/og/rmexchange-trade/$id', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    const card = await readTradeCard({ id: params.id }, null);
    if (!card || card.post.isSensitive) return new Response('Not found', { status: 404 });
    const png = await renderTradeCard(card);
    return new Response(new Uint8Array(png), {
      headers: {
        'Content-Type': 'image/png',
        'Cache-Control': 'public, max-age=600, s-maxage=600',
      },
    });
  }),
});
