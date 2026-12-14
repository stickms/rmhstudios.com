import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workFollowupsApi } from '@/lib/rmh-research/cosci.contract';
import { followups } from '@/lib/rmh-research/cosci/followups.server';
import { followupsBody } from '@/lib/rmh-research/cosci/schemas';
import { libraryJson } from '@/lib/rmh-research/library/library.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { sourceUnavailable } from './source-errors.server';

/**
 * POST /api/research/work/followups { id, sentences }: later papers that use each stated limitation's words, for the
 * signed-in member. Asked only when the member presses "Find later papers". Spends at most 1 OpenAlex credit on a
 * cold cache, within the member's 30 a day. The sentences are matched in memory and never stored or logged.
 * `private, no-store`. 503 when OpenAlex did not answer.
 */
export const route = apiRoute('/api/research/work/followups', {
  POST: implement(
    workFollowupsApi,
    { rateLimit: { policy: 'ai', limit: 20, windowMs: 60_000, prefix: 'rr-followups', scope: 'user' }, body: followupsBody },
    async ({ userId, body }) => {
      try {
        return libraryJson(workFollowupsApi, await followups(body.id, body.sentences, { userId }));
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
