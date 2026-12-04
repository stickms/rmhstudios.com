import { useLocation } from '@tanstack/react-router';
import type { Collection } from '@/lib/games/collections';
import type { LibraryKind } from '@/lib/games/library';
import type { AccessFilter } from '@/lib/games/access-filter';
import { LibraryList } from './LibraryList';
import { PlaytimeNotice, type PlaytimeSettings } from './PlaytimeNotice';

/**
 * The Library tab: the list on the left, the routed page on the right. On phones the
 * list is the page at `/games` and a title replaces it (Steam Mobile's model).
 */
export function LibraryFrame({
  recentIds,
  collections,
  signedIn,
  playtime,
  playtimePending = false,
  kind,
  onKindChange,
  following,
  followedIds,
  onFollowingChange,
  accessFilter,
  onAccessChange,
  children,
}: {
  recentIds: string[];
  collections: Collection[];
  signedIn: boolean;
  /** The member's playtime settings from the server, so the notice needs no fetch. */
  playtime?: PlaytimeSettings;
  /** Drawn by the pending page: the settings are on their way with the loader, so the notice neither shows nor asks. */
  playtimePending?: boolean;
  kind: LibraryKind;
  /** Show only the games the member follows. */
  following: boolean;
  followedIds: string[];
  onFollowingChange: (on: boolean) => void;
  /** The "Can be played with" and "Accessibility" selection, kept in the URL by the route. */
  accessFilter: AccessFilter;
  onAccessChange: (next: AccessFilter) => void;
  onKindChange: (k: LibraryKind) => void;
  children: React.ReactNode;
}) {
  const pathname = useLocation({
    select: (l) => l.pathname,
  });
  const onIndex = pathname === '/games' || pathname === '/games/';
  const activeId = onIndex ? null : (pathname.split('/')[2] ?? null);

  return (
    <div className="stm-lib">
      <LibraryList
        kind={kind}
        onKindChange={onKindChange}
        following={following}
        followedIds={followedIds}
        onFollowingChange={onFollowingChange}
        accessFilter={accessFilter}
        onAccessChange={onAccessChange}
        recentIds={recentIds}
        collections={collections}
        signedIn={signedIn}
        activeId={activeId}
        onIndex={onIndex}
      />
      <main className="stm-main">
        {playtimePending ? null : <PlaytimeNotice initial={playtime} />}
        {/* Keyed by page so a different game remounts the pane and fades up (`.stm-enter`);
            the list beside it stays mounted, so it keeps its scroll and selection. */}
        <div key={pathname} className="stm-enter">
          {children}
        </div>
      </main>
    </div>
  );
}
