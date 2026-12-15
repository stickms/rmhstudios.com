/** Query options for the tracker's endpoints. Client-safe. */
import { contractQuery } from '@/lib/route/route-query';
import {
  deadlockAssetsApi,
  deadlockLookupApi,
  deadlockMatchApi,
  deadlockPlayerApi,
  deadlockStackApi,
} from '@features/deadlock/engine/deadlock.contract';

export const stackQuery = () =>
  contractQuery(['deadlock', 'stack'], deadlockStackApi, undefined, { staleTime: 60_000 });

export const assetsQuery = () =>
  contractQuery(['deadlock', 'assets'], deadlockAssetsApi, undefined, { staleTime: 6 * 60 * 60_000 });

export const playerQuery = (accountId: string) =>
  contractQuery(
    ['deadlock', 'player', accountId],
    deadlockPlayerApi,
    { params: { accountId }, timeoutMs: 60_000 },
    {
      staleTime: 60_000,
      retry: false,
    },
  );

export const matchQuery = (matchId: string) =>
  contractQuery(
    ['deadlock', 'match', matchId],
    deadlockMatchApi,
    { params: { matchId }, timeoutMs: 60_000 },
    {
      staleTime: 60 * 60_000,
      retry: false,
    },
  );

/** A lookup from the search box: the same text asked again within five minutes reads the cache. */
export const lookupQuery = (q: string) =>
  contractQuery(
    ['deadlock', 'lookup', q.trim().toLowerCase()],
    deadlockLookupApi,
    { query: { q } },
    {
      staleTime: 5 * 60_000,
      retry: false,
    },
  );
