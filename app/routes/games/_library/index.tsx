/**
 * /games — the library's Home (the list lives in the `_library` layout beside it).
 *
 * `/games` is the one public index of everything on the site, and the destination
 * `/builds`, `/create?tab=games` and `/apps` redirect to. The player surfaces that
 * used to share this page — party bar, Ranked, Arcade Pass — live at `/arcade`; an
 * old `/games?sub=…` link is sent there.
 */

import { createFileRoute, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { LibraryHomePage } from '@/components/steam/LibraryHomePage';
// Read by `validateSearch` (the route definition, which is in every page's entry) — so
// it comes from the UI-free module, not ArcadeSection.
import { ARCADE_SUB_TABS, type ArcadeSubTab } from '@/components/arcade/arcade-tabs';
import { definePage } from '@/lib/route/define-page';
import { breadcrumbSchema } from '@/lib/schema';
import { catalogItemListSchema } from '@/lib/seo-catalog';
import { getRequestSession } from '@/lib/auth-session.server';
import { getFriendActivity } from '@/lib/games/activity.server';

/** How long the document waits for the Friends section before sending the page without it (the client then asks). */
const FRIENDS_WAIT_MS = 150;

/**
 * The Friends section's data for the first server render, so the section is drawn once, in its final state. Without it
 * every signed-in visit drew "Friends" with three skeleton rows (192px) and, for a member who follows nobody, removed
 * the whole section when the answer came back: the page jumped up by about 200px. Signed out, failed or slow, it is
 * undefined and the section asks for itself as before.
 */
const fetchFriends = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  if (!session) return undefined;
  const wait = new Promise<undefined>((resolve) => setTimeout(resolve, FRIENDS_WAIT_MS));
  return Promise.race([getFriendActivity(session.user.id).catch(() => undefined), wait]);
});


export const Route = createFileRoute('/games/_library/')({
  // `?sub=` was the Arcade block's sub-tab when it lived on this page; it still
  // arrives from old links, and `beforeLoad` forwards it to `/arcade`.
  validateSearch: (search: Record<string, unknown>): { sub?: ArcadeSubTab } =>
    ARCADE_SUB_TABS.includes(search.sub as ArcadeSubTab) ? { sub: search.sub as ArcadeSubTab } : {},
  beforeLoad: ({ search }) => {
    // The leaderboard sub-tab moved to `/compete`; go straight there, not via `/arcade`.
    if (search.sub === 'leaderboard') {
      throw redirect({ to: '/compete', search: { tab: 'leaderboard' } });
    }
    if (search.sub) throw redirect({ to: '/arcade' });
  },
  head: definePage({
    path: '/games',
    title: 'Games and apps | RMH Studios',
    description:
      'Every game and app made at RMH Studios — party games, puzzles, city builders, racers, multiplayer arenas, and tools to watch, listen, study, type and code. Free to play in the browser, no install.',
    jsonLd: () => [
      catalogItemListSchema('game'),
      catalogItemListSchema('app'),
      breadcrumbSchema([{ name: 'Games', path: '/games' }]),
    ],
  }),
  // Server render only: the loader does not run again on hydration, and a client navigation keeps asking from the
  // component (it already has the session and the query cache), so it never waits on this.
  loader: async () => ({
    friends: typeof window === 'undefined' ? await fetchFriends() : undefined,
    friendsAt: Date.now(),
  }),
  component: LibraryHomePage,
});

