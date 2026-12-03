import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { queryOf, readInput } from '@/lib/api/v1/request-input';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { candlesQuery, candlesResponse, symbolPath } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/markets/{sym}/candles — OHLCV bars (?interval, ?from, ?to, ?limit). */
export const Route = createFileRoute('/api/v1/exchange/markets/$sym/candles')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('market', async (ctx) => {
        const p = readInput(ctx.params, symbolPath);
        if (!p.ok) return ctx.error('invalid_request', p.message, 400);
        const q = readInput(queryOf(ctx.request), candlesQuery);
        if (!q.ok) return ctx.error('invalid_request', q.message, 400);
        return forward(ctx, { method: 'GET', path: `/v1/markets/${p.data.sym}/candles`, query: q.data }, candlesResponse);
      }),
    },
  },
});
