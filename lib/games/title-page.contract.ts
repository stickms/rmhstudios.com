/** Contracts for what the Rust title pages are drawn from. Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';
import type { HubPayload } from '@/lib/games/title-page.server';
import type { GameCapabilities } from '@/lib/game-capabilities';
import type { AwardDef } from '@/lib/awards/catalog';

/** A route's head, flattened. */
export interface FlatHead {
  title: string;
  description: string;
  image: string | null;
  imageAlt: string | null;
  noindex: boolean;
  jsonLd: unknown[];
}

export type TitlePage = HubPayload & {
  head: FlatHead;
  /** The title has a page in the Store. */
  inStore: boolean;
  /** It keeps a board of records, so a member may have bests. */
  scored: boolean;
  caps: (GameCapabilities & { sharedAssists: boolean; ownAssists: boolean }) | null;
  awardCatalog: Pick<AwardDef, 'id' | 'name' | 'emoji' | 'priceCoins'>[];
};

export const getTitlePageApi = endpoint<{ res: TitlePage }>()({
  method: 'GET',
  path: '/api/games/title-page/$gameId',
});

/** The guide whose history is read: its title, current text and whether the caller may restore. */
export const getGuideHistoryHeadApi = endpoint<{
  res: {
    id: string;
    gameId: string;
    title: string;
    body: string;
    canRestore: boolean;
  };
}>()({
  method: 'GET',
  path: '/api/games/guide-history/$gameId/$guideId',
});

/** A guide as its page reads it, with the page's head. 404 where the route's loader says not found. */
export const getGuidePageApi = endpoint<{
  res: {
    guide: {
      id: string;
      gameId: string;
      title: string;
      body: string;
      published: boolean;
      removed: boolean;
      isAuthor: boolean;
      author: {
        name: string | null;
        handle: string | null;
        image: string | null;
      };
    };
    head: FlatHead;
  };
}>()({
  method: 'GET',
  path: '/api/games/guide-page/$gameId/$guideId',
});
