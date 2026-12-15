/** Contracts for the Deadlock tracker's endpoints. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { ModeWeights } from './impact';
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
