/**
 * React Query options for a member's highlights on one paper. A write updates this key in place and invalidates
 * `LIBRARY_KEY` too, since the library's rows carry each paper's highlight count.
 */
import { contractQuery } from '@/lib/route/route-query';
import { highlightListApi } from './highlights.contract';

export const highlightsKey = (workId: string) => ['rr', 'hl', workId] as const;

/** The member's highlights on a paper. Turn `enabled` off for a visitor without an account: the route answers 401. */
export const highlightsQueryOptions = (workId: string, enabled = true) =>
  contractQuery(highlightsKey(workId), highlightListApi, { query: { work: workId }, retries: 0 }, { staleTime: 30_000, enabled });
