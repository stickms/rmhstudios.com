import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { firmsResponse } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/firms — the market-making firms' public stats, 15 minutes late, never positions. */
export const Route = createFileRoute('/api/v1/exchange/firms')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('market', (ctx) => forward(ctx, { method: 'GET', path: '/v1/firms' }, firmsResponse)),
    },
  },
});
