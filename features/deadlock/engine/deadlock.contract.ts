/** Contracts for the Deadlock tracker's endpoints. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { ModeWeights } from './impact';
import type {
  AbilityInfo,
  BuildLanguage,
  BuildPage,
  BuildSort,
  HeroBuild,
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
import type { BuildDraft, BuildVisibility, MemberBuild, MemberBuildPage, MemberBuildSummary } from './build';
import type { AdvisorAnswer, AdvisorTurn } from './advisor';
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

/* ------------------------------------------------------------------ */
/*  Members' builds and the build advisor                              */
/* ------------------------------------------------------------------ */

export type CommunitySort = 'top' | 'new';

export const deadlockCommunityBuildsApi = endpoint<{
  query: {
    hero?: number | undefined;
    sort?: CommunitySort | undefined;
    q?: string | undefined;
    author?: string | undefined;
    start?: number | undefined;
  };
  res: MemberBuildPage;
}>()({
  method: 'GET',
  path: '/api/deadlock/community-builds',
});

export interface MyBuilds {
  mine: MemberBuildSummary[];
  saved: MemberBuildSummary[];
  /** The member's Deadlock account, when a Steam sign-in is linked to their RMH account. */
  accountId: number | null;
}

export const deadlockMyBuildsApi = endpoint<{ res: MyBuilds }>()({
  method: 'GET',
  path: '/api/deadlock/my-builds',
});

export const deadlockCreateBuildApi = endpoint<{
  body: { draft: BuildDraft; visibility?: BuildVisibility | undefined; source?: 'site' | 'advisor' | undefined };
  res: MemberBuild;
}>()({
  method: 'POST',
  path: '/api/deadlock/my-builds',
});

export const deadlockImportBuildApi = endpoint<{ body: { input: string }; res: MemberBuild }>()({
  method: 'POST',
  path: '/api/deadlock/my-builds/import',
});

export const deadlockGameBuildsApi = endpoint<{ res: { accountId: number | null; builds: HeroBuild[] } }>()({
  method: 'GET',
  path: '/api/deadlock/my-builds/game',
});

export const deadlockMemberBuildApi = endpoint<{ res: MemberBuild }>()({
  method: 'GET',
  path: '/api/deadlock/member-builds/$slug',
});

export const deadlockUpdateBuildApi = endpoint<{
  body: { draft?: BuildDraft | undefined; visibility?: BuildVisibility | undefined };
  res: MemberBuild;
}>()({
  method: 'PATCH',
  path: '/api/deadlock/member-builds/$slug',
});

export const deadlockDeleteBuildApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/deadlock/member-builds/$slug',
});

export const deadlockForkBuildApi = endpoint<{ res: MemberBuild }>()({
  method: 'POST',
  path: '/api/deadlock/member-builds/$slug/fork',
});

export const deadlockSaveBuildApi = endpoint<{ res: { saved: boolean; saveCount: number } }>()({
  method: 'POST',
  path: '/api/deadlock/member-builds/$slug/save',
});

/** A hero's four abilities, slot 1 to 4, for the build editor and a build's ability order. */
export const deadlockAbilitiesApi = endpoint<{ res: AbilityInfo[] }>()({
  method: 'GET',
  path: '/api/deadlock/heroes/$heroId/abilities',
});

export const deadlockAdvisorApi = endpoint<{
  body: {
    question: string;
    heroId?: number | undefined;
    history?: AdvisorTurn[] | undefined;
    locale?: string | undefined;
  };
  res: AdvisorAnswer;
}>()({
  method: 'POST',
  path: '/api/deadlock/advisor',
});
