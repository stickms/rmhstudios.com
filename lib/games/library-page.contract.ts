/** Contract for what a member's games library is drawn from. Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';
import type { LibraryPage } from '@/lib/games/library-page.server';

/** The viewer's shelves, collections, playtime notice, friends and waiting trades; `member` is null signed out. */
export const getLibraryPageApi = endpoint<{
  res: { member: LibraryPage | null };
}>()({
  method: 'GET',
  path: '/api/games/library',
});
