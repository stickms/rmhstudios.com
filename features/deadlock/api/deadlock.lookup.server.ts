import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockLookupApi } from '@features/deadlock/engine/deadlock.contract';
import { lookup } from '@features/deadlock/engine/read.server';
import { upstream } from '@features/deadlock/engine/respond.server';

const query = z.object({ q: z.string().trim().min(1).max(200) });

/** GET /api/deadlock/lookup?q=: find a Deadlock player by profile link, SteamID or name. */
export const route = apiRoute('/api/deadlock/lookup', {
  GET: implement(
    deadlockLookupApi,
    { auth: 'none', rateLimit: { limit: 20, windowMs: 60_000, prefix: 'deadlock-lookup' }, query },
    async ({ query: q }) => {
      const hits = await upstream(() => lookup(q.q));
      if (hits instanceof Response) return hits;
      return { hits };
    },
  ),
});
