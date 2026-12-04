import { useLocation, useSearch } from '@tanstack/react-router';
import { useSession } from '@/components/Providers';
import { parseAccessParam, ACCESS_OPTIONS, PLAY_OPTIONS } from '@/lib/games/access-filter';
import { PendingGamePage, SliceItPending, SteamPanePending, SteamWebPending, catalogTitle } from './GamePagePending';
import { LibraryFrame } from './LibraryFrame';
import { expectRecents } from './library-hints';
import { LibraryHomeView } from './LibraryHomePage';
import { SteamShell, steamTabFor } from './SteamShell';
import steamCss from './steam.css?url';

const noop = () => undefined;

/**
 * What `/games` shows while the library layout's loader (the member's recents, collections and follows) is on its
 * way: the real library. The frame, the list of every title and the home page's catalog grid are all local, so they
 * draw at once; only the member's "Recent Games" shelf waits, as still covers in its own place. The router's generic
 * pending page used to stand in for all of it: a centred avatar over text lines, on a page that has neither.
 */
export function LibraryPending() {
  const { data: session } = useSession();
  const pathname = useLocation({ select: (l) => l.pathname });
  const search = useSearch({ strict: false }) as {
    kind?: 'game' | 'app';
    following?: true;
    play?: string;
    access?: string;
  };
  const signedIn = !!session;
  const kind = search.kind ?? 'all';
  const following = search.following === true;
  const onIndex = pathname === '/games' || pathname === '/games/';
  return (
    <>
      <SteamStylesheet />
      <LibraryFrame
        recentIds={[]}
        collections={[]}
        signedIn={signedIn}
        kind={kind}
        following={following}
        followedIds={[]}
        onFollowingChange={noop}
        accessFilter={{
          play: parseAccessParam(search.play, PLAY_OPTIONS),
          access: parseAccessParam(search.access, ACCESS_OPTIONS),
        }}
        onAccessChange={noop}
        onKindChange={noop}
        playtimePending
      >
        {onIndex ? (
          <LibraryHomeView
            recentIds={[]}
            followedIds={[]}
            signedIn={signedIn}
            kind={kind}
            following={following}
            recentsPending={signedIn && expectRecents()}
          />
        ) : (
          <LibraryChildPending pathname={pathname} />
        )}
      </LibraryFrame>
    </>
  );
}

/**
 * The library page a cold visit is going to, while the layout's loader runs: a title's page draws its hero, Play button
 * and hub frame from the catalog (`PendingGamePage`); a page with no shape known here gets the pane's ring.
 */
function LibraryChildPending({ pathname }: { pathname: string }) {
  const id = /^\/games\/([^/]+)\/?$/.exec(pathname)?.[1];
  const gameId = id ? decodeURIComponent(id) : undefined;
  if (gameId === 'slice-it') return <SliceItPending />;
  if (gameId && catalogTitle(gameId)) return <PendingGamePage gameId={gameId} />;
  return <SteamPanePending />;
}

/**
 * The Steam palette and layout. The `/games` route links it from `head()`, which only applies once that route's loader
 * has resolved, so a pending page drawn before then would be unstyled text. React hoists this into <head>, holds the
 * pending page until it has loaded, and dedupes it against the route's own link.
 */
function SteamStylesheet() {
  return <link rel="stylesheet" href={steamCss} precedence="default" />;
}

/**
 * `/games` itself pending (the frame's own loader, the first time a visit enters it): the Steam frame, and inside it the
 * library when that is where the visit is going, or a store or community page's own sub-navigation over rows.
 */
export function SteamShellPending() {
  const pathname = useLocation({ select: (l) => l.pathname });
  const tab = steamTabFor(pathname);
  const library = tab === 'library' && !pathname.startsWith('/games/groups');
  return (
    <>
      <SteamStylesheet />
      <SteamShell>
        {library ? (
          <LibraryPending />
        ) : tab === 'store' || tab === 'community' ? (
          <SteamWebPending nav={tab} />
        ) : (
          <SteamPanePending />
        )}
      </SteamShell>
    </>
  );
}
