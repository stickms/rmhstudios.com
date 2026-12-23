/** GET /api/toolbox/bingo-sets/public  sets their owners made public, last changed first */
import { z } from 'zod';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { publicBingoSetsApi } from '@/lib/toolbox/bingo-sets.contract';
import { listPublicBingoSets } from '@/lib/toolbox/bingo-sets.server';

export const route = apiRoute('/api/toolbox/bingo-sets/public', {
  GET: implement(
    publicBingoSetsApi,
    {
      auth: 'optional',
      rateLimit: 'read',
      microCache: false,
      query: z.object({ cursor: z.string().max(10).optional() }),
    },
    async ({ userId, query }) =>
      // Not the same for everyone: people the caller has a block with are left out.
      Response.json(await listPublicBingoSets(userId, query.cursor), {
        headers: { 'Cache-Control': 'private, no-store' },
      }),
  ),
});
