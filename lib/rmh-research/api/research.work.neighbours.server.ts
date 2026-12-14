import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workNeighboursApi } from '@/lib/rmh-research/cosci.contract';
import { neighbours } from '@/lib/rmh-research/cosci/neighbours.server';
import { neighboursQuery } from '@/lib/rmh-research/cosci/schemas';
import { libraryJson } from '@/lib/rmh-research/library/library.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/work/neighbours?id=W…&strand=related|cocited: papers like this one, for the signed-in member.
 * The page asks when the panel comes into view (related) or on the member's request (cocited), never from a loader
 * or a preload. Spends at most 1 OpenAlex credit (related) or 2 (cocited) on a cold cache, within the member's 30 a
 * day. `private, no-store`: the rows say which papers are in the member's library. 503 when OpenAlex answered nothing.
 */
export const route = apiRoute('/api/research/work/neighbours', {
  GET: implement(
    workNeighboursApi,
    { rateLimit: { limit: 30, windowMs: 60_000, prefix: 'rr-neighbours', scope: 'user' }, query: neighboursQuery },
    async ({ userId, query }) => {
      try {
        return libraryJson(workNeighboursApi, await neighbours(query.id, query.strand, { userId }));
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
