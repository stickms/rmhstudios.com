import { useLayoutEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useParams } from '@tanstack/react-router';
import { useSession } from '@/components/Providers';
import { markRouteArrival } from '@/components/ui/arrive';
import { PageFrame } from '../PageLayout';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { Spine } from '@/components/ui/spine';
import { Tabs } from '@/components/ui/tabs';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { useKudosTabLabel } from '@/components/gifting/useKudosTabLabel';
import { RMHarkCardSkeletons, SpineStationSkeleton } from '../RMHarkCardSkeleton';
import { ProfileActivityHeatmapSkeleton } from '@/components/profile/ProfileActivityHeatmapLazy';
import '@/components/profile/profile.css';

/**
 * The profile while its loader runs (the `/u/$userid` route's `pendingComponent`, and `ProfileColumn` on the rare
 * client fetch): `ProfileHero`'s geometry with the person's details reserved, the real tab bar (the tabs every profile
 * has; Likes and Guestbook depend on the person and join when it lands) and the posts panel's own skeleton. One loading
 * shape from the click to the posts, instead of the generic page, then a spinner, then the profile.
 */
const EMPTY_ACTIVITY = { days: {}, total: 0 };

export function ProfilePending() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const userid = useParams({ strict: false, select: (p) => (p as { userid?: string }).userid });
  const viewer = session?.user as { id?: string; handle?: string | null } | undefined;
  const key = userid?.replace(/^@/, '').toLowerCase();
  // The row is on every profile but the viewer's own (signed out included), as in ProfileHero.
  const ownProfile = !!viewer && key !== undefined && (key === viewer.id?.toLowerCase() || key === viewer.handle?.toLowerCase());
  const kudosTabLabel = useKudosTabLabel();
  return (
    <div className="flex flex-col" aria-busy="true">
      <LoadingStatus label={t('loading-profile', { defaultValue: 'Loading profile…' })} />
      <header className="profile-head grid sm:grid-cols-[1fr_auto] sm:gap-x-4" aria-hidden>
        {/* Avatar (64px) beside the name (`t-title`) and the handle (`t-meta mt-1`). */}
        <div className="flex items-center gap-4">
          <Skeleton className="size-16 shrink-0 rounded-full" />
          <div className="min-w-0 flex-1">
            <SkeletonText variant="t-title" widths={['10ch']} />
            <SkeletonText variant="t-meta" widths={['7rem']} className="mt-1" />
          </div>
        </div>
        {/* Share and copy-link, the two icon actions beside it. */}
        <div className="flex items-center gap-1 sm:col-start-2 sm:row-span-[20] sm:self-start">
          <Skeleton className="size-9 rounded-site" />
          <Skeleton className="size-9 rounded-site" />
        </div>
        <SkeletonText variant="t-body" lines={2} widths={['92%', '60%']} className="mt-3 max-w-2xl" />
        {/* Follow and Message. */}
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <Skeleton className="h-9 w-24 rounded-site" />
          <Skeleton className="h-9 w-24 rounded-site" />
        </div>
        {/* Followers, following, RMHarks; then the joined date line. */}
        <div className="mt-4 flex flex-wrap items-baseline gap-x-5">
          <SkeletonText variant="t-body" widths={['6rem']} />
          <SkeletonText variant="t-body" widths={['6rem']} />
          <SkeletonText variant="t-body" widths={['5rem']} />
        </div>
        <SkeletonText variant="t-meta" widths={['9rem']} className="mt-3" />
        {/* The achievement strip's slot (empty until it has badges), then, on someone else's profile, "Notify me about
            builds" and "Add to list". */}
        <div className="mt-3" />
        {ownProfile ? null : (
          <div className="mt-3 flex flex-wrap gap-2">
            <Skeleton className="h-9 w-52 rounded-site pointer-coarse:h-11" />
            <Skeleton className="h-9 w-28 rounded-site pointer-coarse:h-11" />
          </div>
        )}
      </header>
      {/* The posting heatmap sits above the tab bar, so its box is held too: most profiles people open have posted in
          its 26-week window, and without it the tabs and posts dropped about 180px when the profile landed. */}
      <div aria-hidden className="pt-4">
        <ProfileActivityHeatmapSkeleton activity={EMPTY_ACTIVITY} />
      </div>
      <div className="scroll-mt-4 py-3">
        <Tabs
          tabs={[
            { id: 'rmharks', label: t('rmharks-label', { defaultValue: 'RMHarks' }) },
            { id: 'achievements', label: t('achievements', { defaultValue: 'Achievements' }) },
            { id: 'kudos', label: kudosTabLabel },
          ]}
          value="rmharks"
          onChange={() => {}}
        />
      </div>
      <Spine>
        <SpineStationSkeleton numbered />
        <RMHarkCardSkeletons count={4} />
      </Spine>
    </div>
  );
}

/**
 * The profile route's `pendingComponent` (loaded lazily by the route: a pending component is not split out of the route
 * module, so a static one would sit in the entry chunk). The profile's shape inside the page frame; the profile that
 * replaces it fades in, as after the router's generic pending page (Steel M9).
 */
export function ProfileRoutePending() {
  useLayoutEffect(() => () => markRouteArrival('site'), []);
  return (
    <PageFrame>
      <ProfilePending />
    </PageFrame>
  );
}
