import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { queryOf, readBody, readInput } from '@/lib/api/v1/request-input';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import {
  cancelAllQuery,
  cancelAllResponse,
  newOrderBody,
  order,
  ordersQuery,
  ordersResponse,
} from '@/lib/exchange/contracts';

/**
 * /api/v1/exchange/orders — place an order (POST, honours Idempotency-Key), list your orders (GET), cancel all
 * your open orders, optionally in one symbol (DELETE ?symbol=).
 */
export const Route = createFileRoute('/api/v1/exchange/orders')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('account', async (ctx) => {
        const q = readInput(queryOf(ctx.request), ordersQuery);
        if (!q.ok) return ctx.error('invalid_request', q.message, 400);
        return forward(ctx, { method: 'GET', path: '/v1/orders', query: q.data }, ordersResponse);
      }),
      POST: exchangeHandler(
        'trade',
        async (ctx) => {
          const b = await readBody(ctx.request, newOrderBody);
          if (!b.ok) return ctx.error('invalid_request', b.message, 400);
          return forward(ctx, { method: 'POST', path: '/v1/orders', body: b.data }, order);
        },
        { idempotent: true },
      ),
      DELETE: exchangeHandler('trade', async (ctx) => {
        const q = readInput(queryOf(ctx.request), cancelAllQuery);
        if (!q.ok) return ctx.error('invalid_request', q.message, 400);
        return forward(ctx, { method: 'DELETE', path: '/v1/orders', query: q.data }, cancelAllResponse);
      }),
    },
  },
});
