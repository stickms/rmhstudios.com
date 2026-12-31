/**
 * Contracts for what the game pages are drawn from: a title's page, a guide and its history, and the
 * Community Hub. Client-safe: types only. Writes have their own contracts and endpoints.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { AlsoPlayed } from '@/lib/games/store-types';
import type { LibraryExtras } from '@/lib/games/detail-types';
import type { ReviewView, RatingAgg, GuideSummary } from '@/lib/games/reviews';
import type { PatchNoteItem } from '@/lib/arcade/updates';
import type { FollowState } from '@/lib/arcade/updates.contract';
import type { TrickView } from '@/lib/trick-week/trick-week';
import type { BoardReplay } from '@/lib/game/replay-library';
import type { personalBestsSchema } from '@/lib/game/personal-bests-schema';
import type { HubData, ThreadPage } from '@/lib/games/hub-types';

type PersonalBestsData = z.infer<typeof personalBestsSchema>;

export interface HubPayload {
  gameId: string;
  /** Apps share the namespace (`/games/$gameId`) but have no reviews or guides. */
  kind: 'game' | 'app';
  title: string;
  description: string;
  tags: string[];
  playHref: string;
  image: string | null;
  bannerUrl: string | null;
  /** The title as a wordmark image, or null (the hero then shows the title as text). */
  logoUrl: string | null;
  hue: number;
  agg: RatingAgg;
  reviews: ReviewView[];
  guides: GuideSummary[];
  signedIn: boolean;
  /** I1: show the AI "How do I play?" panel. */
  aiEnabled: boolean;
  /** R21: last week's winning Nightrail trick (Nightrail hub only). */
  trickOfTheWeek: TrickView | null;
  /** The viewer's activity, the title's achievements, friends and community. */
  extras: LibraryExtras;
  /** Titles people who play this also play (public players, totals only). */
  alsoPlayed: AlsoPlayed[];
  /** The latest three patch notes and the viewer's follow state; null for an app or an off-site title. */
  updates: { notes: PatchNoteItem[]; follow: FollowState } | null;
  /** The game's top public replays; null when the title records no replays (no Replays section). */
  replays: BoardReplay[] | null;
  /**
   * The signed-in player's record history in a scored game, so "Your bests" is decided on the server (drawn with its
   * rows, or not at all) instead of a client skeleton that then vanished for a player with no records. Null when it
   * does not apply or the read failed; the card then asks for itself.
   */
  personalBests: PersonalBestsData | null;
}

export interface GuideData {
  id: string;
  gameId: string;
  title: string;
  body: string;
  published: boolean;
  isAuthor: boolean;
  /** A moderator removed this guide; only its author is sent it (s14-08). */
  removed?: boolean;
  author: {
    name: string | null;
    handle: string | null;
    image: string | null;
  };
}

export interface GuidePayload {
  gameId: string;
  guide: GuideData | null; // null = "new" draft editor
}

export interface GuideHistoryPayload {
  gameId: string;
  guide: { id: string; title: string; body: string; canRestore: boolean };
}

export const getGamePageApi = endpoint<{ res: HubPayload }>()({
  method: 'GET',
  path: '/api/games/$id/page',
});

/** `guideId` "new" is the editor for a signed-in member (`guide: null`). */
export const getGuidePageApi = endpoint<{ res: GuidePayload }>()({
  method: 'GET',
  path: '/api/games/$id/guides/$guideId',
});

/** The guide's author and admins only. */
export const getGuideHistoryPageApi = endpoint<{ res: GuideHistoryPayload }>()({
  method: 'GET',
  path: '/api/games/$id/guides/$guideId/history',
});

export const getGameHubApi = endpoint<{ query: { page?: number }; res: HubData }>()({
  method: 'GET',
  path: '/api/games/hub/$gameId',
});

export const getHubThreadApi = endpoint<{ res: ThreadPage }>()({
  method: 'GET',
  path: '/api/games/hub/$gameId/t/$threadId',
});
