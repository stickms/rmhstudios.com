/** Contracts for the games Store's front and one title's page. Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';
import type { PatchNoteItem } from '@/lib/arcade/updates';
import type { FollowState } from '@/lib/arcade/updates.contract';
import type { RatingAgg, ReviewView } from '@/lib/games/reviews';
import type { StoreData, StoreTitle } from '@/lib/games/store-types';

/** A title's Store page: what the catalog says, and the reviews and patch notes as the viewer may see them. */
export type StoreTitlePageData = StoreTitle & {
  signedIn: boolean;
  /** Empty for an app: only games take reviews. */
  agg: RatingAgg;
  reviews: ReviewView[];
  /** The latest patch notes and the viewer's follow state; null for a title with no patch notes. */
  updates: { notes: PatchNoteItem[]; follow: FollowState } | null;
};

/** What a title's page says of itself (`storeTitleHead`). */
export type StoreTitleHeadData = {
  title: string;
  description: string;
  /** The structured data, as JSON text. */
  jsonLd: string;
};

export const getStoreFrontApi = endpoint<{
  query: { tag?: string; q?: string };
  res: StoreData;
}>()({
  method: 'GET',
  path: '/api/games/store',
});

/** 404 for a title the Store does not list. */
export const getStoreTitleApi = endpoint<{
  res: { page: StoreTitlePageData; head: StoreTitleHeadData };
}>()({
  method: 'GET',
  path: '/api/games/store/$id',
});
