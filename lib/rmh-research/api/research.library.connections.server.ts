import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { libraryConnectionsApi } from '@/lib/rmh-research/cosci.contract';
import { connections } from '@/lib/rmh-research/cosci/connections.server';
import { connectionsQuery } from '@/lib/rmh-research/cosci/schemas';
import { libraryJson } from '@/lib/rmh-research/library/library.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/library/connections?tag=…&peek=1: how the signed-in member's saved papers connect. The library
 * page peeks on load (nothing asked of OpenAlex) and works them out only when the member presses "Find connections":
 * about 5 credits cold for 200 papers, within the member's 30 a day. `private, no-store`. 503 when OpenAlex answered
 * nothing.
 */
export const route = apiRoute('/api/research/library/connections', {
  GET: implement(
    libraryConnectionsApi,
    { rateLimit: { limit: 6, windowMs: 60_000, prefix: 'rr-lib-connections', scope: 'user' }, query: connectionsQuery },
    async ({ userId, query }) => {
      try {
        return libraryJson(libraryConnectionsApi, { result: await connections({ userId }, { tag: query.tag, peek: query.peek === '1' }) });
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
