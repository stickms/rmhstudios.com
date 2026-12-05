import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { exchangeHandler } from '@/lib/exchange/api.server';
import { ExchangeUnavailableError, rmxSecret } from '@/lib/exchange/client.server';
import { mintStreamToken } from '@/lib/exchange/stream-token.server';
import { getUserTier } from '@/lib/entitlements';
import { hasExchangeColo } from '@/lib/entitlements/tiers';

/**
 * POST /api/v1/exchange/stream-token — a 5-minute token for the private WebSocket channels (orders, fills, account).
 * The token's `colo` claim (colocated order entry over the socket) needs both the member's entitled tier at mint
 * time — Pro (`starter`) and above — and a caller that may trade (a key with `trade:orders`, or the session).
 */
export const Route = createFileRoute('/api/v1/exchange/stream-token')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      POST: exchangeHandler('account', async (ctx) => {
        const secret = rmxSecret();
        if (!secret) throw new ExchangeUnavailableError('RMX_INTERNAL_SECRET is not set');
        const colo = ctx.canTrade && hasExchangeColo(await getUserTier(ctx.userId!));
        return ctx.json(mintStreamToken(ctx.userId!, secret, Date.now(), colo));
      }),
    },
  },
});
