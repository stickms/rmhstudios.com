import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { marketsResponse } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/markets — every RMexcHange instrument and whether its session is open. */
export const Route = createFileRoute('/api/v1/exchange/markets')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('market', (ctx) => forward(ctx, { method: 'GET', path: '/v1/markets' }, marketsResponse)),
    },
  },
});
