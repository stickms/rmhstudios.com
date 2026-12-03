import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { exchangeHandler } from '@/lib/exchange/api.server';
import { ExchangeUnavailableError, rmxSecret } from '@/lib/exchange/client.server';
import { mintStreamToken } from '@/lib/exchange/stream-token.server';

/** POST /api/v1/exchange/stream-token — a 5-minute token for the private WebSocket channels (orders, fills, account). */
export const Route = createFileRoute('/api/v1/exchange/stream-token')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      POST: exchangeHandler('account', async (ctx) => {
        const secret = rmxSecret();
        if (!secret) throw new ExchangeUnavailableError('RMX_INTERNAL_SECRET is not set');
        return ctx.json(mintStreamToken(ctx.userId!, secret));
      }),
    },
  },
});
