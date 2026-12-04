import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { readInput } from '@/lib/api/v1/request-input';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { order, orderIdPath } from '@/lib/exchange/contracts';

/** DELETE /api/v1/exchange/orders/{id} — cancel one of your open orders. */
export const Route = createFileRoute('/api/v1/exchange/orders/$id')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      DELETE: exchangeHandler('trade', async (ctx) => {
        const p = readInput(ctx.params, orderIdPath);
        if (!p.ok) return ctx.error('invalid_request', p.message, 400);
        return forward(ctx, { method: 'DELETE', path: `/v1/orders/${p.data.id}` }, order);
      }),
    },
  },
});
