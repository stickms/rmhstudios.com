import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { countPendingTrades } from '@/lib/cards/trades.server';
import { getGamesShellApi } from '@/lib/games/shell.contract';

/** GET /api/games/shell — the count the `/games` layout's loader gives its frame (app/routes/games.tsx), for the Rust pages. */
export const route = apiRoute('/api/games/shell', {
  GET: implement(getGamesShellApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId }) => {
    const pendingTrades = userId ? await countPendingTrades(userId) : 0;
    return Response.json({ pendingTrades }, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
});
