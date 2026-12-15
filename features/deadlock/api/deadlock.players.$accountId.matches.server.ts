import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockPlayerMatchesApi } from '@features/deadlock/engine/deadlock.contract';
import { getPlayerMatches } from '@features/deadlock/engine/read.server';
import { accountParam, badAccount, notFound, upstream } from '@features/deadlock/engine/respond.server';

const query = z.object({
  offset: z.coerce.number().int().min(0).max(100_000).optional(),
  filter: z.enum(['all', 'matchmade', 'ranked', 'unranked', 'private']).optional(),
  hero: z.coerce.number().int().min(1).max(10_000).optional(),
});

/** GET /api/deadlock/players/$accountId/matches: a page of the match history, filtered by mode and hero. */
export const route = apiRoute('/api/deadlock/players/$accountId/matches', {
  GET: implement(
    deadlockPlayerMatchesApi,
    { auth: 'none', rateLimit: { limit: 60, windowMs: 60_000, prefix: 'deadlock-matches' }, query },
    async ({ params, query: q }) => {
      const accountId = accountParam(params.accountId);
      if (!accountId) return badAccount();
      const page = await upstream(() =>
        getPlayerMatches(accountId, { offset: q.offset ?? 0, filter: q.filter ?? 'all', heroId: q.hero }),
      );
      if (page instanceof Response) return page;
      return page ?? notFound();
    },
  ),
});
