import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getElectionMarketsApi } from '@/lib/elections/elections.contract';
import { db } from '@/lib/db.server';
import { serializeMarket } from '@/lib/predictions/predictions.server';
import { ELECTION_MARKET_KEYS } from '@/lib/elections/markets.server';

/**
 * GET /api/elections/markets — the coin markets on this election, newest first, with their
 * implied odds. Public and viewer-independent (no positions); trading happens on /predictions.
 */
export const route = apiRoute('/api/elections/markets', {
  GET: implement(
    getElectionMarketsApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 10, sMaxAge: 15 },
      etag: false,
      microCache: false,
      label: 'elections.markets',
    },
    async () => {
      const rows = await db.prediction.findMany({
        where: {
          resolverKey: { in: [...ELECTION_MARKET_KEYS] },
          status: { in: ['OPEN', 'RESOLVED_YES', 'RESOLVED_NO'] },
        },
        orderBy: [{ createdAt: 'desc' }],
        take: 24,
      });
      return Response.json({ markets: rows.map((r) => serializeMarket(r)) });
    },
  ),
});
