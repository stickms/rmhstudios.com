import { apiRoute } from '@/lib/api/route.server';
import { z } from 'zod';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { buyStorefrontProductApi } from '@/lib/storefront/storefront.contract';
import { buyProduct, StorefrontError } from '@/lib/listings/product.server';
import { grantAchievement } from '@/lib/achievements/engine.server';

// The price the buyer confirmed. Optional so a page loaded before this shipped
// can still buy; the storefront always sends it.
const buySchema = z.object({ expectedPrice: z.number().int().min(1).max(1_000_000).optional() });

/** POST /api/storefront/products/$id/buy — purchase a product with coins. */
export const route = apiRoute('/api/storefront/products/$id/buy', {
  POST: implement(
    buyStorefrontProductApi,
    {
      rateLimit: { limit: 20, windowMs: 60_000, prefix: 'storefront-buy' },
      body: buySchema,
      allowEmptyBody: true,
    },
    async ({ userId, params, body }) => {
      try {
        const result = await buyProduct(params.id, userId, body.expectedPrice);
        await grantAchievement(result.creatorId, 'creator.first_sale').catch(() => {});
        const { creatorId: _creatorId, ...payload } = result;
        return { success: true as const, ...payload };
      } catch (error) {
        if (error instanceof StorefrontError) {
          // The seller changed the price after the buyer confirmed: nothing was
          // charged, and the page reloads to show the new price.
          if (error.message === 'PRICE_CHANGED') {
            return Response.json({ ...refusalBody('CONFLICT') }, { status: 409 });
          }
          const map: Record<string, [string, number]> = {
            UNAVAILABLE: ['Product unavailable', 404],
            OWN_PRODUCT: ["You can't buy your own product", 400],
            ALREADY_OWNED: ['You already own this', 409],
            INSUFFICIENT_COINS: ['Not enough coins', 400],
          };
          const [msg, status] = map[error.message] ?? ['Purchase failed', 400];
          return Response.json({ error: msg }, { status });
        }
        throw error;
      }
    },
  ),
});
