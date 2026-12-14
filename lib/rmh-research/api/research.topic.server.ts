import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { parsePicks } from '@/lib/rmh-research/cosci/topic';
import { topicQuery } from '@/lib/rmh-research/cosci/schemas';
import { libraryJson, libraryRefusal } from '@/lib/rmh-research/library/library.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { topic } from '@/lib/rmh-research/scholar/topics.server';
import { topicApi } from '@/lib/rmh-research/topics.contract';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/topic?q=…&pick=…&order=…&page=…: "Papers on a topic" for the signed-in member. Words cost nothing
 * (OpenAlex's autocompletes, kept a day); the papers carrying every pick are one list call (1 credit, kept a day for
 * everyone), within the member's 30 a day. `private, no-store`. 503 when OpenAlex answered nothing.
 */
export const route = apiRoute('/api/research/topic', {
  GET: implement(
    topicApi,
    { rateLimit: { limit: 20, windowMs: 60_000, prefix: 'rr-topic', scope: 'user' }, query: topicQuery },
    async ({ userId, query }) => {
      const picks = parsePicks(query.pick);
      if (!picks) return libraryRefusal(refusalBody('INVALID_INPUT'), 400);
      try {
        return libraryJson(topicApi, await topic({ userId }, { q: query.q, picks, order: query.order, page: query.page }));
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
