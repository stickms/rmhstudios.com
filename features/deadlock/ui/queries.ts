/** Query options for the tracker's endpoints. Client-safe. */
import { contractQuery } from '@/lib/route/route-query';
import type { BuildLanguage, BuildSort, LeaderboardRegion, MetaFilters } from '@features/deadlock/engine/meta';
import {
  deadlockAbilitiesApi,
  deadlockAssetsApi,
  deadlockCommunityBuildsApi,
  deadlockGameBuildsApi,
  deadlockMemberBuildApi,
  deadlockMyBuildsApi,
  type CommunitySort,
  deadlockBuildsApi,
  deadlockHeroApi,
  deadlockHeroesApi,
  deadlockItemsApi,
  deadlockLeaderboardApi,
  deadlockPatchesApi,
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

/* The global pages: the server caches each for an hour or so, and so does the reader. */

const META = { staleTime: 10 * 60_000, retry: false } as const;

export const heroesQuery = (f: MetaFilters) =>
  contractQuery(
    ['deadlock', 'meta', 'heroes', f.rank, f.window],
    deadlockHeroesApi,
    { query: f, timeoutMs: 90_000 },
    META,
  );

export const heroQuery = (heroId: string, f: MetaFilters) =>
  contractQuery(
    ['deadlock', 'meta', 'hero', heroId, f.rank, f.window],
    deadlockHeroApi,
    { params: { heroId }, query: f, timeoutMs: 120_000 },
    META,
  );

export const itemsQuery = (f: MetaFilters, hero: number | undefined) =>
  contractQuery(
    ['deadlock', 'meta', 'items', f.rank, f.window, hero ?? 0],
    deadlockItemsApi,
    { query: { ...f, hero }, timeoutMs: 90_000 },
    META,
  );

export const buildsQuery = (q: {
  hero?: number | undefined;
  sort: BuildSort;
  lang: BuildLanguage | 'any';
  q: string;
  start: number;
}) =>
  contractQuery(
    ['deadlock', 'meta', 'builds', q.hero ?? 0, q.sort, q.lang, q.q.toLowerCase(), q.start],
    deadlockBuildsApi,
    {
      query: { hero: q.hero, sort: q.sort, lang: q.lang, q: q.q || undefined, start: q.start || undefined },
      timeoutMs: 45_000,
    },
    { staleTime: 5 * 60_000, retry: false },
  );

export const leaderboardQuery = (region: LeaderboardRegion, hero: number | undefined) =>
  contractQuery(
    ['deadlock', 'meta', 'leaderboard', region, hero ?? 0],
    deadlockLeaderboardApi,
    { query: { region, hero }, timeoutMs: 45_000 },
    { staleTime: 5 * 60_000, retry: false },
  );

export const patchesQuery = () =>
  contractQuery(['deadlock', 'meta', 'patches'], deadlockPatchesApi, { timeoutMs: 30_000 }, META);

/* Members' builds: the reader's own lists change with every save, so they are kept briefly. */

export const communityBuildsQuery = (q: { hero?: number | undefined; sort: CommunitySort; q: string; start: number }) =>
  contractQuery(
    ['deadlock', 'member-builds', 'community', q.hero ?? 0, q.sort, q.q.toLowerCase(), q.start],
    deadlockCommunityBuildsApi,
    { query: { hero: q.hero, sort: q.sort, q: q.q || undefined, start: q.start || undefined } },
    { staleTime: 30_000, retry: false },
  );

export const myBuildsQuery = () =>
  contractQuery(['deadlock', 'member-builds', 'mine'], deadlockMyBuildsApi, undefined, {
    staleTime: 15_000,
    retry: false,
  });

export const gameBuildsQuery = () =>
  contractQuery(
    ['deadlock', 'member-builds', 'game'],
    deadlockGameBuildsApi,
    { timeoutMs: 45_000 },
    {
      staleTime: 5 * 60_000,
      retry: false,
    },
  );

export const memberBuildQuery = (slug: string) =>
  contractQuery(
    ['deadlock', 'member-builds', 'one', slug],
    deadlockMemberBuildApi,
    { params: { slug } },
    {
      staleTime: 15_000,
      retry: false,
    },
  );

export const abilitiesQuery = (heroId: number) =>
  contractQuery(
    ['deadlock', 'abilities', heroId],
    deadlockAbilitiesApi,
    { params: { heroId: String(heroId) }, timeoutMs: 45_000 },
    { staleTime: 6 * 60 * 60_000, retry: false },
  );
