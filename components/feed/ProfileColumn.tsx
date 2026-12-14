import { lazy, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { Link } from '@tanstack/react-router';
import { ProfileShowcase } from '@/components/profile/ProfileShowcase';
import { ProfileHero } from '@/components/profile/ProfileHero';
import { ProfileActivity, ProfileActivityFetched } from '@/components/profile/ProfileActivityHeatmapLazy';
import { useProfileSong } from '@/hooks/useProfileSong';
import type { ProfileData } from '@/components/profile/profile-types';
import { useUserDisplayStore } from '@/stores/userDisplayStore';
import { useShelvesTab } from '@/components/reading/useShelvesTab';
import { useKudosTabLabel } from '@/components/gifting/useKudosTabLabel';
import { ProfileDialogs } from './profile-column/ProfileDialogs';
import type { SocialModalKind } from './profile-column/ProfileDialogs';
import { ProfilePending } from './profile-column/ProfilePending';
import { ProfilePostsPanel } from './profile-column/ProfilePostsPanel';
import { ProfileTabBar } from './profile-column/ProfileTabBar';
import { PROFILE_TAB_CHUNKS, ProfileTabPanels } from './profile-column/ProfileTabPanels';
import { achievementsQuery } from './AchievementsColumn';
import { useQueryClient } from '@tanstack/react-query';
import { orFallback } from '@/lib/errors/settle';
import { applyViewerChange, profileThemeStyle } from './profile-column/profile-column-state';
import type { ProfileTab } from './profile-column/profile-column-state';
import { useProfileActions } from './profile-column/useProfileActions';
import { useProfileLoader } from './profile-column/useProfileLoader';
import { useProfilePosts } from './profile-column/useProfilePosts';
import { useProfileTab } from './profile-column/useProfileTab';

// P11 gifting (G4) — the birthday chip loads only when needed.
const BirthdayBadge = lazy(() => import('@/components/gifting/BirthdayBadge'));

export function ProfileColumn({
  userId,
  initialProfile,
}: {
  userId: string;
  /**
   * Profile prefetched by the route loader. `undefined`= no loader (fall back
   * to the client fetch); `null`= loader ran and the user wasn't found.
   */
  initialProfile?: ProfileData | null;
}) {
  const { t } = useTranslation('feed');
  const { profile, setProfile, loading, notFound } = useProfileLoader(userId, initialProfile);
  const [tab, setTab] = useProfileTab(userId);
  const [showEdit, setShowEdit] = useState(false);
  // `?edit=1` opens the editor on your own profile: Settings › Edit profile links here for name, bio and avatar,
  // which are edited in place rather than on a settings page. The param is dropped once used.
  const isOwn = !!profile?.isOwnProfile;
  useEffect(() => {
    if (!isOwn) return;
    const url = new URL(window.location.href);
    if (url.searchParams.get('edit') !== '1') return;
    setShowEdit(true);
    url.searchParams.delete('edit');
    window.history.replaceState(window.history.state, '', url.pathname + url.search + url.hash);
  }, [isOwn]);
  const [tipOpen, setTipOpen] = useState(false);
  const [tipMounted, setTipMounted] = useState(false);
  const [giftOpen, setGiftOpen] = useState(false);
  const [socialModal, setSocialModal] = useState<SocialModalKind | null>(null);
  const kudosTabLabel = useKudosTabLabel();
  const shelvesTab = useShelvesTab(profile?.id, !!profile?.isOwnProfile);

  // Use freshest user data from cache (may have been updated by RMHark fetches)
  const cachedUser = useUserDisplayStore((state) =>
    profile ? state.cache[profile.id] : undefined,
  );
  const displayName = cachedUser?.name ?? profile?.name;
  const displayImage = cachedUser?.image ?? profile?.image;

  const posts = useProfilePosts(userId, profile, loading, tab);

  // Profile song (P7): tap-to-play preview or tap-to-load Spotify embed; nothing
  // is fetched or loaded until the visitor taps.
  const song = useProfileSong(
    profile
      ? { spotifyId: profile.profileSongSpotifyId, previewUrl: profile.profileSongPreviewUrl }
      : null,
  );

  const actions = useProfileActions(userId, profile, setProfile);
  // Steel M9: a profile fetched on the client replaces its skeleton; one handed over by the loader does not fade.
  const arrival = useArrival(!loading);

  // Set by the head's achievements badge. The scroll waits for the Achievements list to arrive: before it, a short
  // profile is not tall enough to bring the tab bar up.
  const scrollToTabsRef = useRef(false);
  const onAchievementsLoaded = () => {
    if (!scrollToTabsRef.current) return;
    scrollToTabsRef.current = false;
    // Runs from the list's effect, after it rendered, so the page is already tall enough.
    document.getElementById('profile-tabs')?.scrollIntoView({ block: 'start' });
  };

  // A tab is warmed before it is picked (the strip calls this on idle for the nearest tabs, and on hover, focus or
  // press): the liked posts, the person's achievements, or a lazy panel's code.
  const qc = useQueryClient();
  const prefetchTab = (next: ProfileTab) => {
    if (next === 'likes') posts.ensureLikesLoaded();
    else if (next === 'achievements' && profile) void qc.prefetchQuery(achievementsQuery(profile.id));
    else {
      const load = PROFILE_TAB_CHUNKS[next];
      if (load) void orFallback(load(), null, { source: 'profile:warm-tab' });
    }
  };

  const handleTabChange = (newTab: ProfileTab) => {
    setTab(newTab);
    if (newTab === 'likes') posts.ensureLikesLoaded();
  };

  if (loading) {
    // Only without loader data (the route hands the profile over): the profile's own shape, as the route's pending page.
    return <ProfilePending />;
  }

  if (notFound || !profile) {
    return (
      <div className={cn('flex flex-col items-start gap-2 py-8', arrival)}>
        <h1 className="t-title">{t('user-not-found', { defaultValue: 'User not found' })}</h1>
        <p className="t-body text-site-text-muted">
          {t('user-not-found-desc', { defaultValue: "This user doesn't exist." })}
        </p>
        <Button asChild className="mt-2">
          <Link to="/">{t('go-home', { defaultValue: 'Go Home' })}</Link>
        </Button>
      </div>
    );
  }

  return (
    <div
      className={cn('flex flex-col', profile.cosmetics?.theme && 'profile-themed', arrival)}
      style={profileThemeStyle(profile)}
    >
      <ProfileHero
        profile={profile}
        displayName={displayName}
        displayImage={displayImage}
        signedIn={actions.signedIn}
        isPlaying={song.isPlaying}
        membershipBusy={actions.membershipBusy}
        messageSending={actions.messageSending}
        messageError={actions.messageError}
        onTogglePlay={song.toggle}
        onEdit={() => setShowEdit(true)}
        onFollow={actions.handleFollowToggle}
        onMessage={actions.handleMessage}
        onTip={() => {
          setTipMounted(true);
          setTipOpen(true);
        }}
        onGift={() => setGiftOpen(true)}
        onJoinMembership={actions.handleJoinMembership}
        onShowSocial={setSocialModal}
        onViewerChange={(patch) => setProfile((prev) => applyViewerChange(prev, patch))}
        activity={
          // The pool's last row, so it must not arrive late: the loader sends its data with the page (and a person
          // with no posts in the window gets nothing, decided on the server). Only a client refetch fetches it.
          profile.activity ? (
            <ProfileActivity userId={profile.id} activity={profile.activity} />
          ) : (
            <ProfileActivityFetched userId={profile.id} />
          )
        }
        onShowAchievements={() => {
          // Open the person's Achievements tab and bring it into view: the badge sits in the head, the tab far below.
          scrollToTabsRef.current = true;
          handleTabChange('achievements');
        }}
      />

      {profile.birthdayToday && (
        <ArrivalSuspense>
          <BirthdayBadge />
        </ArrivalSuspense>
      )}

      <div className="mb-6 empty:hidden">
        <ProfileShowcase
          modules={profile.modules ?? []}
          isOwner={profile.isOwnProfile}
          profile={{
            id: profile.id,
            followerCount: profile.followerCount,
            followingCount: profile.followingCount,
            rmharkCount: profile.rmharkCount,
            status: profile.status ?? null,
          }}
        />
      </div>

      <ProfileTabBar
        profile={profile}
        tab={tab}
        onChange={handleTabChange}
        shelvesTab={shelvesTab}
        kudosTabLabel={kudosTabLabel}
        prefetch={prefetchTab}
      />

      {tab === 'rmharks' && (
        <ProfilePostsPanel kind="rmharks" profile={profile} list={posts.rmharks} />
      )}

      {tab === 'likes' && <ProfilePostsPanel kind="likes" profile={profile} list={posts.likes} />}

      <ProfileTabPanels
        onAchievementsLoaded={onAchievementsLoaded}
        tab={tab}
        profile={profile}
        onGuestbookModeChange={(mode) => setProfile((p) => (p ? { ...p, guestbookMode: mode } : p))}
      />

      <ProfileDialogs
        userId={userId}
        profile={profile}
        setProfile={setProfile}
        displayName={displayName}
        displayImage={displayImage}
        song={song}
        tipMounted={tipMounted}
        tipOpen={tipOpen}
        onTipOpenChange={setTipOpen}
        giftOpen={giftOpen}
        onGiftOpenChange={setGiftOpen}
        showEdit={showEdit}
        onCloseEdit={() => setShowEdit(false)}
        socialModal={socialModal}
        onCloseSocial={() => setSocialModal(null)}
      />
    </div>
  );
}
