import { z } from 'zod';
import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { buyThemeApi } from '@/lib/themes/themes.contract';
import { buyTheme, ThemeError, ThemePriceChanged } from '@/lib/themes/themes.server';

/** The price the buyer was shown; the charge is that price or nothing. */
const buyBody = z.object({
  expectedPrice: z.number().int().min(1).max(1_000_000),
});

/** POST /api/themes/:id/buy — purchase a published theme with coins. */
export const route = apiRoute('/api/themes/$id/buy', {
  POST: implement(
    buyThemeApi,
    { rateLimit: { limit: 20, windowMs: 60_000, prefix: 'theme-buy' }, body: buyBody },
    async ({ params, session, body }) => {
      try {
        const result = await buyTheme(session.user.id, params.id, body.expectedPrice);
        return { ok: true as const, balance: result.balance };
      } catch (e) {
        // The author republished at another price after the buyer saw it: nothing was charged.
        if (e instanceof ThemePriceChanged) {
          return Response.json({ ...refusalBody('PRICE_CHANGED'), price: e.price }, { status: 409 });
        }
        if (e instanceof ThemeError) {
          const status = e.message === 'NOT_FOR_SALE' ? 404 : 400;
          return Response.json({ error: e.message }, { status });
        }
        throw e;
      }
    },
  ),
});
