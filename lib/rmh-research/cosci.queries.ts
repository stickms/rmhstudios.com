/**
 * React Query options for the co-scientist tools. Members only, and never prefetched: each is enabled by the page
 * when the panel comes into view or on the member's request, so nothing spends a credit on a hover or a preload.
 */
import { contractQuery } from '@/lib/route/route-query';
import { workNeighboursApi, type Strand } from './cosci.contract';

export const neighboursQueryOptions = (id: string, strand: Strand, enabled: boolean) =>
  contractQuery(['rr', 'nb', id, strand], workNeighboursApi, { query: { id, strand }, retries: 0 }, { staleTime: 60 * 60_000, enabled });
