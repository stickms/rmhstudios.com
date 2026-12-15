import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockItemsApi } from '@features/deadlock/engine/deadlock.contract';
import { getItemBoard } from '@features/deadlock/engine/meta.server';
import { upstream } from '@features/deadlock/engine/respond.server';
import { metaQuery } from '@features/deadlock/engine/meta-query';

const query = metaQuery.extend({ hero: z.coerce.number().int().min(1).max(100_000).optional() });

/** GET /api/deadlock/items: every item's win rate, pick rate and buy time, over every hero or one. */
export const route = apiRoute('/api/deadlock/items', {
  GET: implement(
    deadlockItemsApi,
    { auth: 'none', rateLimit: { limit: 60, windowMs: 60_000, prefix: 'deadlock-meta' }, query },
    async ({ query: q }) => {
      const board = await upstream(() =>
        getItemBoard({ rank: q.rank ?? 'all', window: q.window ?? 'patch' }, q.hero ?? null),
      );
      if (board instanceof Response) return board;
      return Response.json(board, { headers: { 'Cache-Control': 'public, max-age=600' } });
    },
  ),
});
