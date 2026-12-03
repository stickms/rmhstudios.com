import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { readInput } from '@/lib/api/v1/request-input';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { symbolPath, tickerResponse } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/markets/{sym}/ticker — last price, top of book and the session's range. */
export const Route = createFileRoute('/api/v1/exchange/markets/$sym/ticker')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('market', async (ctx) => {
        const p = readInput(ctx.params, symbolPath);
        if (!p.ok) return ctx.error('invalid_request', p.message, 400);
        return forward(ctx, { method: 'GET', path: `/v1/markets/${p.data.sym}/ticker` }, tickerResponse);
      }),
    },
  },
});
