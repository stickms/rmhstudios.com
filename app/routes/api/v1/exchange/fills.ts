import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { queryOf, readInput } from '@/lib/api/v1/request-input';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { fillsQuery, fillsResponse } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/fills — your fills, newest first (?symbol, ?limit, ?before). */
export const Route = createFileRoute('/api/v1/exchange/fills')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('account', async (ctx) => {
        const q = readInput(queryOf(ctx.request), fillsQuery);
        if (!q.ok) return ctx.error('invalid_request', q.message, 400);
        return forward(ctx, { method: 'GET', path: '/v1/fills', query: q.data }, fillsResponse);
      }),
    },
  },
});
