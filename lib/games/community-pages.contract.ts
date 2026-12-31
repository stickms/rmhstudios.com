/**
 * What the Community Hub, discussion and player profile pages are drawn from, as the Rust pages ask for it.
 * Client-safe: types only.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { HubData, ThreadPage } from '@/lib/games/hub-types';
import type { SteamProfile } from '@/lib/games/community-types';

/** One title's hub; 404 for a title that has none. */
export const getHubPageApi = endpoint<{
  query: { page?: string };
  res: HubData;
}>()({
  method: 'GET',
  path: '/api/games/hub-page/$gameId',
});

/** One discussion; 404 when it is not this title's or is gone. */
export const getThreadPageApi = endpoint<{
  res: ThreadPage;
}>()({
  method: 'GET',
  path: '/api/games/thread-page/$gameId/$threadId',
});

/** A player's profile as this viewer may see it; 404 when nobody answers to the id or handle. */
export const getProfilePageApi = endpoint<{
  res: { profile: SteamProfile; signedIn: boolean };
}>()({
  method: 'GET',
  path: '/api/games/profile-page/$id',
});
