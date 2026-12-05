import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { seasonResponse } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/seasons/current — the running season's id and dates. */
export const Route = createFileRoute('/api/v1/exchange/seasons/current')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('market', (ctx) =>
        forward(ctx, { method: 'GET', path: '/v1/seasons/current' }, seasonResponse),
      ),
    },
  },
});
