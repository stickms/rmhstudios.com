import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { checkRateLimit } from '@/lib/rate-limit.server';
import { ExchangeUnavailableError } from '@/lib/exchange/client.server';
import { buildTradeSnapshot, shareAuthor, toTradeCard } from '@/lib/exchange/trade-share.server';

const query = z.union([
  z.object({
    kind: z.literal('closed'),
    symbol: z.string().regex(/^[A-Z0-9]{1,8}$/),
    orderId: z.string().regex(/^\d{1,20}$/),
  }),
  z.object({ kind: z.literal('open'), symbol: z.string().regex(/^[A-Z0-9]{1,8}$/) }),
]);

/**
 * GET /api/rmexchange/share/preview?kind=closed|open&symbol&orderId — the card the signed-in member would share, priced
 * from their own fills exactly as the post will be. Nothing is stored; posting prices it again.
 */
export const route = apiRoute('/api/rmexchange/share/preview', {
  GET: defineHandler({}, async ({ request, userId }) => {
    const parsed = query.safeParse(Object.fromEntries(new URL(request.url).searchParams));
    if (!parsed.success) return Response.json({ error: 'Invalid trade' }, { status: 400 });
    const rl = await checkRateLimit(userId, { limit: 20, windowMs: 60_000, prefix: 'exchange-share-preview' });
    if (!rl.allowed)
      return Response.json(
        { error: 'Too many requests' },
        { status: 429, headers: { 'Retry-After': String(rl.retryAfter) } },
      );
    try {
      const built = await buildTradeSnapshot(userId, parsed.data);
      if (!built.ok)
        return Response.json({ error: 'That trade cannot be shared.', code: built.code }, { status: built.status });
      const card = toTradeCard(
        { ...built.snapshot, id: '', postId: '', showAmount: true, createdAt: new Date() },
        await shareAuthor(userId),
      );
      return Response.json(card, { headers: { 'Cache-Control': 'private, no-store' } });
    } catch (err) {
      if (err instanceof ExchangeUnavailableError)
        return Response.json({ error: 'The exchange is unavailable. Try again shortly.' }, { status: 503 });
      throw err;
    }
  }),
});
