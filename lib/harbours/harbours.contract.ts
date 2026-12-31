/** The harbours API, as a game uses it. docs/harbours.md says the same in words. */
import type { z } from 'zod';
import type {
  answerVoyageBody,
  friendHarbourBody,
  landedBody,
  openHarbourBody,
  partHarbourBody,
  sendVoyageBody,
} from '@/lib/harbours/schema';
import { endpoint } from '@/lib/contract/endpoint';

/** Item, as the game calls it, to how many. */
export type Goods = Record<string, number>;

export interface FriendHarbour {
  id: string;
  name: string;
  owner: string;
  /** What its game last said about it, unread by the site. */
  about: unknown;
  /** Seconds since its world was last open. */
  away: number;
}

export interface Voyage {
  id: string;
  /** The side this harbour is on: `from` sent the ship. */
  side: 'from' | 'to';
  /** The other harbour, null once it is gone. */
  friend: string | null;
  friendName: string;
  cargo: Goods;
  take: Goods;
  pay: Goods;
  state: 'open' | 'agreed' | 'home';
  turn: 'from' | 'to';
  rev: number;
  /** Seconds until the ship is there, or home again once the voyage is no longer open. */
  wait: number;
}

export interface HarbourState {
  harbour: { id: string; name: string; code: string };
  friends: FriendHarbour[];
  /** Those this harbour has not said `landed` for, the oldest first. */
  voyages: Voyage[];
}

export type HarbourErrorCode =
  | 'sign_in'
  | 'not_found'
  | 'not_host'
  | 'no_harbour'
  | 'no_friend'
  | 'moved_on'
  | 'at_sea'
  | 'full'
  | 'bad_input';

export const openHarbourApi = endpoint<{
  body: z.infer<typeof openHarbourBody>;
  res: HarbourState;
}>()({
  method: 'PUT',
  path: '/api/harbours/$id',
});
export const friendHarbourApi = endpoint<{
  body: z.infer<typeof friendHarbourBody>;
  res: HarbourState;
}>()({
  method: 'POST',
  path: '/api/harbours/$id/friends',
});
export const partHarbourApi = endpoint<{
  body: z.infer<typeof partHarbourBody>;
  res: HarbourState;
}>()({
  method: 'POST',
  path: '/api/harbours/$id/part',
});
export const sendVoyageApi = endpoint<{
  body: z.infer<typeof sendVoyageBody>;
  res: HarbourState;
}>()({
  method: 'POST',
  path: '/api/harbours/$id/voyages',
});
export const answerVoyageApi = endpoint<{
  body: z.infer<typeof answerVoyageBody>;
  res: HarbourState;
}>()({
  method: 'POST',
  path: '/api/harbours/$id/answer',
});
export const landedApi = endpoint<{
  body: z.infer<typeof landedBody>;
  res: HarbourState;
}>()({
  method: 'POST',
  path: '/api/harbours/$id/landed',
});
