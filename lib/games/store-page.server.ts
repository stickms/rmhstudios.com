/**
 * One title's Store page as a viewer sees it. The React route's loader and `GET /api/games/store/$id` both call this,
 * so what a viewer is shown cannot differ between them.
 */
import { getFollowState, latestPatchNotes, updatesGame } from '@/lib/arcade/updates.server';
import { getRatingAgg, listReviews } from '@/lib/games/meta.server';
import type { StoreTitlePageData } from '@/lib/games/store.contract';
import { getStoreTitle } from '@/lib/games/store.server';
import { storeTitleHead } from '@/lib/games/store-title-head.server';

/** Null for a title the Store does not list. `viewerId` is the session's user, or null signed out. */
export async function getStoreTitlePage(id: string, viewerId: string | null) {
  const title = await getStoreTitle(id);
  if (!title) return null;
  const isGame = title.card.kind === 'game';
  const [reviews, agg, updates] = await Promise.all([
    isGame ? listReviews(id, viewerId) : [],
    isGame ? getRatingAgg(id) : { average: 0, count: 0 },
    isGame && updatesGame(id)
      ? Promise.all([latestPatchNotes(id, 2), getFollowState(viewerId, id)]).then(([notes, follow]) => ({
          notes,
          follow,
        }))
      : null,
  ]);
  const page: StoreTitlePageData = {
    ...title,
    signedIn: !!viewerId,
    reviews,
    agg,
    updates,
  };
  return { page, head: storeTitleHead(title, agg) };
}
