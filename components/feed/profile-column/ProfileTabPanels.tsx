import { lazy } from 'react';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { Spinner } from '@/components/ui/spinner';
import { GuestbookSkeleton } from '@/components/profile/GuestbookSkeleton';
import type { ProfileData } from '@/components/profile/profile-types';
import { AchievementsColumn } from '../AchievementsColumn';
import type { ProfileTab } from './profile-column-state';

// Plan U15 — loaded the first time the tab is opened, never on a plain profile view.
const loadGuestbook = () => import('@/components/profile/GuestbookPanel');
const GuestbookPanel = lazy(loadGuestbook);
// P13 reading (L7) — the shelves panel is lazy; only the tiny tab hook ships with the column.
// P11 gifting (G4) — the kudos panel loads only when needed.
const loadKudos = () => import('@/components/gifting/KudosPanel');
const loadShelves = () => import('@/components/reading/ProfileShelves');
const KudosPanel = lazy(loadKudos);
const ProfileShelvesPanel = lazy(loadShelves);

/** The code a lazy tab opens with, for the tab strip to warm before it is picked. */
export const PROFILE_TAB_CHUNKS: Partial<Record<ProfileTab, () => Promise<unknown>>> = {
  guestbook: loadGuestbook,
  kudos: loadKudos,
  shelves: loadShelves,
};

/** The kudos and shelves chunks (their panels draw their own shapes once loaded). */
function PanelFallback() {
  return (
    <div className="flex justify-center py-12">
      <Spinner />
    </div>
  );
}

/** The non-post tab bodies: achievements, guestbook, kudos and shelves. */
export function ProfileTabPanels({
  tab,
  profile,
  onGuestbookModeChange,
  onAchievementsLoaded,
}: {
  tab: ProfileTab;
  profile: ProfileData;
  onGuestbookModeChange: (mode: string) => void;
  /** The Achievements list has data (AchievementsColumn self-fetches from the public API). */
  onAchievementsLoaded?: () => void;
}) {
  return (
    <>
      {tab === 'achievements' && (
        <div className="p-4">
          <AchievementsColumn userId={profile.id} hideHeader onLoaded={onAchievementsLoaded} />
        </div>
      )}

      {tab === 'guestbook' && (
        <ArrivalSuspense fallback={<GuestbookSkeleton />}>
          <GuestbookPanel ownerId={profile.id} onModeChange={onGuestbookModeChange} />
        </ArrivalSuspense>
      )}

      {tab === 'kudos' && (
        <ArrivalSuspense fallback={<PanelFallback />}>
          <KudosPanel ownerId={profile.id} isOwner={profile.isOwnProfile} />
        </ArrivalSuspense>
      )}

      {tab === 'shelves' && (
        <ArrivalSuspense fallback={<PanelFallback />}>
          <ProfileShelvesPanel ownerId={profile.id} />
        </ArrivalSuspense>
      )}
    </>
  );
}
