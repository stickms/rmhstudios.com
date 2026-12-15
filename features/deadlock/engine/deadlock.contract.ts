/** Contracts for the Deadlock tracker's endpoints. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { ModeWeights } from './impact';
import type {
  BuildLanguage,
  BuildPage,
  BuildSort,
  HeroDetail,
  HeroMetaBoard,
  ItemMetaBoard,
  Leaderboard,
  LeaderboardRegion,
  MetaWindow,
  PatchNote,
  RankBracket,
  RankShare,
} from './meta';
import type { Briefing, DeadlockAssets, LookupHit, MatchBoard, MatchLine, PlayerReport, StackOverview } from './types';

export type MatchFilterParam = 'all' | 'matchmade' | 'ranked' | 'unranked' | 'private';

export const deadlockStackApi = endpoint<{ res: StackOverview }>()({
  method: 'GET',
  path: '/api/deadlock/stack',
});

export const deadlockAssetsApi = endpoint<{ res: DeadlockAssets }>()({
  method: 'GET',
  path: '/api/deadlock/assets',
});

export const deadlockPlayerApi = endpoint<{ res: PlayerReport }>()({
  method: 'GET',
  path: '/api/deadlock/players/$accountId',
});

export const deadlockPlayerMatchesApi = endpoint<{
  query: { offset?: number | undefined; filter?: MatchFilterParam | undefined; hero?: number | undefined };
  res: { matches: MatchLine[]; total: number };
}>()({
  method: 'GET',
  path: '/api/deadlock/players/$accountId/matches',
});

export const deadlockLookupApi = endpoint<{ query: { q: string }; res: { hits: LookupHit[] } }>()({
  method: 'GET',
  path: '/api/deadlock/lookup',
});

export const deadlockMatchApi = endpoint<{ res: MatchBoard }>()({
  method: 'GET',
  path: '/api/deadlock/matches/$matchId',
});

export const deadlockAddMemberApi = endpoint<{
  body: { account: string; displayName?: string | undefined };
  res: { ok: true; accountId: number; added: number };
}>()({
  method: 'POST',
  path: '/api/deadlock/members',
});

/** What an admin may change on a stack member's profile; a field left out is kept, null clears it. */
export interface MemberProfilePatch {
  displayName?: string | null | undefined;
  nickname?: string | null | undefined;
  bio?: string | null | undefined;
}

export const deadlockUpdateMemberApi = endpoint<{
  body: MemberProfilePatch;
  res: { ok: true };
}>()({
  method: 'PATCH',
  path: '/api/deadlock/members/$accountId',
});

export const deadlockRemoveMemberApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/deadlock/members/$accountId',
});

export const deadlockSyncMemberApi = endpoint<{ res: { ok: true; added: number } }>()({
  method: 'POST',
  path: '/api/deadlock/members/$accountId/sync',
});

/** The stack page's order, top first. Members left out keep their place after the ones listed. */
export const deadlockStackOrderApi = endpoint<{ body: { accountIds: number[] }; res: { ok: true } }>()({
  method: 'PUT',
  path: '/api/deadlock/stack/order',
});

/** How much each kind of game counts toward impact (`impact.ts`). */
export const deadlockSettingsApi = endpoint<{
  body: { weights: ModeWeights };
  res: { ok: true; weights: ModeWeights };
}>()({
  method: 'PUT',
  path: '/api/deadlock/settings',
});

export const deadlockBriefingApi = endpoint<{ res: { ok: true; briefing: Briefing | null } }>()({
  method: 'POST',
  path: '/api/deadlock/briefing',
});

export const deadlockImageApi = endpoint<{ query: { src: string }; res: Blob }>()({
  method: 'GET',
  path: '/api/deadlock/img',
});

/* The global pages: figures over every parsed game, community builds, leaderboards and patch notes (`meta.ts`). */

type MetaQuery = { rank?: RankBracket | undefined; window?: MetaWindow | undefined };

export const deadlockHeroesApi = endpoint<{ query: MetaQuery; res: HeroMetaBoard }>()({
  method: 'GET',
  path: '/api/deadlock/heroes',
});

export const deadlockHeroApi = endpoint<{ query: MetaQuery; res: HeroDetail }>()({
  method: 'GET',
  path: '/api/deadlock/heroes/$heroId',
});

export const deadlockItemsApi = endpoint<{
  query: { rank?: RankBracket | undefined; window?: MetaWindow | undefined; hero?: number | undefined };
  res: ItemMetaBoard;
}>()({
  method: 'GET',
  path: '/api/deadlock/items',
});

export const deadlockBuildsApi = endpoint<{
  query: {
    hero?: number | undefined;
    sort?: BuildSort | undefined;
    lang?: BuildLanguage | 'any' | undefined;
    q?: string | undefined;
    start?: number | undefined;
  };
  res: BuildPage;
}>()({
  method: 'GET',
  path: '/api/deadlock/builds',
});

export const deadlockLeaderboardApi = endpoint<{
  query: { region?: LeaderboardRegion | undefined; hero?: number | undefined };
  res: Leaderboard & { ranks: RankShare[] };
}>()({
  method: 'GET',
  path: '/api/deadlock/leaderboard',
});

export const deadlockPatchesApi = endpoint<{ res: { notes: PatchNote[] } }>()({
  method: 'GET',
  path: '/api/deadlock/patches',
});
