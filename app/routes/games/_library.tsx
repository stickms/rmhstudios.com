/**
 * The Library tab (pathless): the list of every game and app on the left, the routed
 * page on the right. Owns the `?kind=` filter (`/apps` redirects to `?kind=app`) and
 * the viewer's recents, so the list survives navigation between titles.
 */

import { useEffect } from 'react';
import { createFileRoute, lazyRouteComponent, Outlet, useNavigate } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { LibraryFrame } from '@/components/steam/LibraryFrame';
import { rememberHasRecents } from '@/components/steam/library-hints';
import { getRequestSession } from '@/lib/auth-session.server';
import { getPlaytimeSettings, listRecentGameIds } from '@/lib/playtime/playtime.server';
import { listCollections } from '@/lib/games/collections.server';
import { listFollowedGameIds } from '@/lib/arcade/updates.server';
import type { LibraryKind } from '@/lib/games/library';
import {
  ACCESS_OPTIONS,
  PLAY_OPTIONS,
  parseAccessParam,
  serializeAccessParam,
  type AccessFilter,
} from '@/lib/games/access-filter';
import { orFallback } from '@/lib/errors/settle';

const fetchRecents = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  const userId = session?.user.id;
  // The playtime notice's settings ride along so the banner is in the first render for the members who should see it,
  // instead of arriving after a fetch and pushing the page down (components/steam/PlaytimeNotice.tsx). A failed read
  // leaves it undefined and the notice asks for itself, as it did.
  const [recentIds, collections, followedIds, playtime] = userId
    ? await Promise.all([
        listRecentGameIds(userId),
        listCollections(userId),
        listFollowedGameIds(userId),
        orFallback(getPlaytimeSettings(userId), undefined, { source: 'route:games-playtime' }),
      ])
    : [[] as string[], [], [] as string[], undefined];
  return { recentIds, collections, followedIds, playtime, signedIn: !!userId };
});

export const Route = createFileRoute('/games/_library')({
  validateSearch: (
    search: Record<string, unknown>,
  ): { kind?: 'game' | 'app'; following?: true; play?: string; access?: string } => ({
    ...(search.kind === 'game' || search.kind === 'app' ? { kind: search.kind } : {}),
    // The member's followed games only (`/games?following=1`).
    ...(search.following === true || search.following === 1 || search.following === '1' || search.following === 'true'
      ? { following: true as const }
      : {}),
    // Access filters, comma-separated and in display order so a selection is one URL (`?play=keyboard&access=no-timed-input`).
    ...(serializeAccessParam(parseAccessParam(search.play, PLAY_OPTIONS))
      ? { play: serializeAccessParam(parseAccessParam(search.play, PLAY_OPTIONS)) as string }
      : {}),
    ...(serializeAccessParam(parseAccessParam(search.access, ACCESS_OPTIONS))
      ? { access: serializeAccessParam(parseAccessParam(search.access, ACCESS_OPTIONS)) as string }
      : {}),
  }),
  head: () => ({ meta: [{ title: 'Library | RMH Studios' }] }),
  loader: () => fetchRecents(),
  component: LibraryLayout,
  // The frame, the list and the catalog grid are local: they draw while only the member's own shelves wait. Lazy, so
  // it stays off the entry chunk (see games.tsx); the router preloads it with the route.
  pendingComponent: lazyRouteComponent(() => import('@/components/steam/LibraryPending'), 'LibraryPending'),
});

function LibraryLayout() {
  const { recentIds, collections, followedIds, playtime, signedIn } = Route.useLoaderData();
  const { kind = 'all', following = false, play, access } = Route.useSearch();
  const navigate = useNavigate();
  // The next pending library page reserves the Recent Games shelf only if this member has one.
  useEffect(() => {
    if (signedIn) rememberHasRecents(recentIds.length > 0);
  }, [signedIn, recentIds.length]);

  return (
    <LibraryFrame
      recentIds={recentIds}
      collections={collections}
      signedIn={signedIn}
      playtime={playtime}
      kind={kind}
      following={following}
      accessFilter={{ play: parseAccessParam(play, PLAY_OPTIONS), access: parseAccessParam(access, ACCESS_OPTIONS) }}
      onAccessChange={(next: AccessFilter) =>
        void navigate({
          to: '.',
          search: ((prev: Record<string, unknown>) => ({
            ...prev,
            play: serializeAccessParam(next.play),
            access: serializeAccessParam(next.access),
          })) as never,
          replace: true,
        })
      }
      followedIds={followedIds}
      onFollowingChange={(on: boolean) =>
        void navigate({
          to: '.',
          search: ((prev: Record<string, unknown>) => ({
            ...prev,
            following: on ? true : undefined,
          })) as never,
          replace: true,
        })
      }
      onKindChange={(k: LibraryKind) =>
        void navigate({
          to: '.',
          search: ((prev: Record<string, unknown>) => ({
            ...prev,
            kind: k === 'all' ? undefined : k,
          })) as never,
          replace: true,
        })
      }
    >
      <Outlet />
    </LibraryFrame>
  );
}
