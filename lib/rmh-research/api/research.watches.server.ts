import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { libraryJson, libraryRefusal } from '@/lib/rmh-research/library/library.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { WATCH_LIMIT, watchAddApi, watchListApi } from '@/lib/rmh-research/watches.contract';
import { watchAddBody } from '@/lib/rmh-research/watch/schemas';
import { addWatch, listWatches } from '@/lib/rmh-research/watch/watches.server';
import { sourceUnavailable } from './source-errors.server';

/**
 * /api/research/watches, for the signed-in member only. GET lists their weekly watches; POST watches a set of picks,
 * named by the server from OpenAlex's free single records. Both answer `private, no-store`: the body is one member's
 * own list.
 */
export const route = apiRoute('/api/research/watches', {
  GET: implement(watchListApi, { rateLimit: 'read' }, async ({ userId }) =>
    libraryJson(watchListApi, { watches: await listWatches(userId), limit: WATCH_LIMIT }),
  ),
  POST: implement(watchAddApi, { rateLimit: 'write', body: watchAddBody }, async ({ userId, body }) => {
    let res;
    try {
      res = await addWatch(userId, body.pick);
    } catch (err) {
      if (!(err instanceof SourceError)) throw err;
      return sourceUnavailable(err);
    }
    if (res.ok) return libraryJson(watchAddApi, { watch: res.watch });
    if (res.reason === 'limit') {
      return libraryRefusal(refusalBody('QUOTA_EXCEEDED', { scope: 'research-watches', limit: WATCH_LIMIT }), 413);
    }
    if (res.reason === 'not-found') return libraryRefusal(refusalBody('NOT_FOUND'), 404);
    return libraryRefusal({ ...refusalBody('INVALID_INPUT'), field: 'pick' }, 400);
  }),
});
