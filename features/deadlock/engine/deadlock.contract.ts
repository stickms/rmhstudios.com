/** Contracts for the Deadlock tracker's endpoints. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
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

export const deadlockUpdateMemberApi = endpoint<{
  body: { displayName: string | null };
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

export const deadlockBriefingApi = endpoint<{ res: { ok: true; briefing: Briefing | null } }>()({
  method: 'POST',
  path: '/api/deadlock/briefing',
});

export const deadlockImageApi = endpoint<{ query: { src: string }; res: Blob }>()({
  method: 'GET',
  path: '/api/deadlock/img',
});
