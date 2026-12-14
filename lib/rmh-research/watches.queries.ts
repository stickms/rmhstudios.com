/** React Query options for a member's weekly watches. Members only, never prefetched. */
import { contractQuery } from '@/lib/route/route-query';
import { watchListApi } from './watches.contract';

export const WATCHES_KEY = ['rr', 'watches'] as const;

export const watchListOptions = (enabled: boolean) =>
  contractQuery(WATCHES_KEY, watchListApi, { retries: 0 }, { staleTime: 60_000, enabled });
