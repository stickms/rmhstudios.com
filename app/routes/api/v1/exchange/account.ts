import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { accountResponse } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/account — your cash, positions and fee tier this season (opens the account on first call). */
export const Route = createFileRoute('/api/v1/exchange/account')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('account', (ctx) => forward(ctx, { method: 'GET', path: '/v1/account' }, accountResponse)),
    },
  },
});
