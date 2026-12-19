/**
 * React Query options for "Papers on a topic". Members only, never prefetched: the page enables the query when a
 * member has given words or picks, so nothing is asked on a hover or a preload.
 */
import { contractQuery } from '@/lib/route/route-query';
import type { TopicSearch } from './params';
import { topicApi } from './topics.contract';

/** `namesOnly`: a signed-out reader's call, answered with the picks' names and no list; kept apart from a member's. */
export const topicQueryOptions = (s: TopicSearch, enabled: boolean, namesOnly = false) =>
  contractQuery(
    ['rr', 'topic', namesOnly ? 'names' : 'member', s.q ?? '', s.pick ?? '', s.order ?? 'cited', s.page ?? 1],
    topicApi,
    {
      query: { ...(s.q ? { q: s.q } : {}), ...(s.pick ? { pick: s.pick } : {}), order: s.order ?? 'cited', page: s.page ?? 1 },
      retries: 0,
    },
    { staleTime: 10 * 60_000, enabled },
  );
