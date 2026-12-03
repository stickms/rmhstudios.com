import { createFileRoute } from '@tanstack/react-router';
import { apiOptions } from '@/lib/api/with-developer-api.server';
import { queryOf, readInput } from '@/lib/api/v1/request-input';
import { exchangeHandler, forward } from '@/lib/exchange/api.server';
import { withDisplayNames } from '@/lib/exchange/leaderboard.server';
import { leaderboardQuery, leaderboardUpstream } from '@/lib/exchange/contracts';

/** GET /api/v1/exchange/leaderboard — a season's members ranked by percentage return (?season, default current). */
export const Route = createFileRoute('/api/v1/exchange/leaderboard')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),
      GET: exchangeHandler('market', async (ctx) => {
        const q = readInput(queryOf(ctx.request), leaderboardQuery);
        if (!q.ok) return ctx.error('invalid_request', q.message, 400);
        return forward(ctx, { method: 'GET', path: '/v1/leaderboard', query: q.data }, leaderboardUpstream, withDisplayNames);
      }),
    },
  },
});
