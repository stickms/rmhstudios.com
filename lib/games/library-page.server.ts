/**
 * What a member's games library is drawn from: the route loaders (`app/routes/games/_library.tsx` and its index) and
 * GET /api/games/library, which the Rust page asks, both read it here.
 */
import { countPendingTrades } from '@/lib/cards/trades.server';
import { orFallback } from '@/lib/errors/settle';
import { getFriendActivity } from '@/lib/games/activity.server';
import type { FriendActivity } from '@/lib/games/activity-types';
import { listCollections } from '@/lib/games/collections.server';
import { getPlaytimeSettings, listRecentGameIds } from '@/lib/playtime/playtime.server';

/** How long the document waits for the Friends section before sending the page without it (the client then asks). */
const FRIENDS_WAIT_MS = 150;

export async function libraryShelves(userId: string) {
  // The playtime notice's settings ride along so the banner is in the first render for the members who should see it,
  // instead of arriving after a fetch and pushing the page down (components/steam/PlaytimeNotice.tsx). A failed read
  // leaves it undefined and the notice asks for itself, as it did.
  const [recentIds, collections, playtime] = await Promise.all([
    listRecentGameIds(userId),
    listCollections(userId),
    orFallback(getPlaytimeSettings(userId), undefined, {
      source: 'route:games-playtime',
    }),
  ]);
  return { recentIds, collections, playtime };
}

export function friendsSoon(userId: string): Promise<FriendActivity | undefined> {
  const wait = new Promise<undefined>((resolve) => setTimeout(resolve, FRIENDS_WAIT_MS));
  return Promise.race([getFriendActivity(userId).catch(() => undefined), wait]);
}

export async function libraryPage(userId: string) {
  const [shelves, friends, pendingTrades] = await Promise.all([
    libraryShelves(userId),
    friendsSoon(userId),
    countPendingTrades(userId),
  ]);
  return { ...shelves, friends, pendingTrades };
}

export type LibraryPage = Awaited<ReturnType<typeof libraryPage>>;
