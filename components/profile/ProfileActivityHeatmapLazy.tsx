import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { preloadable } from '@/components/ui/preloadable';
import { Skeleton } from '@/components/ui/skeleton';
import { orFallback } from '@/lib/errors/settle';
import { postingStreaks, windowDays } from '@/lib/profile/activity';

type Activity = { days: Record<string, number>; total: number };

/**
 * Plan U15: the heatmap's code is its own chunk. It is requested as soon as the profile's own code has loaded (this
 * module is part of it, which the router fetches alongside the route's loader), so by the time the page renders it is
 * usually there and `preloadable` draws it with no suspension at all; until then the fallback holds its exact box.
 */
const ProfileActivityHeatmap = preloadable(() => import('./ProfileActivityHeatmap'));
if (typeof window !== 'undefined') {
  void orFallback(ProfileActivityHeatmap.preload(), null, { source: 'profile-heatmap-chunk' });
}

/**
 * The heatmap's box while its chunk loads, at its real size: the section's rule and padding, the summary line and the
 * streak line when the data has one, the grid with one still cell per day in the grid's own columns, and the legend
 * line. Built from the same data the heatmap will draw, so the box is exact and the tab bar below never moves.
 */
export function ProfileActivityHeatmapSkeleton({ activity }: { activity: Activity }) {
  const { t } = useTranslation('feed');
  const { weeks, streak } = useMemo(() => {
    const days = windowDays(activity.days, new Date());
    return { weeks: Math.max(1, Math.ceil(days.length / 7)), streak: postingStreaks(days).longest > 1 };
  }, [activity]);
  return (
    <section
      data-slot="profile-activity"
      className="lq-activity"
      aria-busy="true"
      aria-label={t('activity-title', { defaultValue: 'Posting activity' })}
    >
      {/* The heatmap's lines (20px line boxes, 8px apart): the summary, then the streak when there is one. */}
      <div aria-hidden className="lq-activity__line flex h-5 items-center">
        <Skeleton className="h-2.5 w-64 max-w-full" />
      </div>
      {streak ? (
        <div aria-hidden className="lq-activity__line flex h-5 items-center">
          <Skeleton className="h-2.5 w-80 max-w-full" />
        </div>
      ) : null}
      <div aria-hidden className="lq-activity__grid" style={{ gridTemplateColumns: `repeat(${weeks}, minmax(0, 14px))` }}>
        {Array.from({ length: weeks }, (_, wi) => (
          <div key={wi} className="grid gap-0.5">
            {Array.from({ length: 7 }, (_, di) => (
              <Skeleton key={di} className="lq-activity__cell aspect-square w-full" />
            ))}
          </div>
        ))}
      </div>
      <div aria-hidden className="lq-activity__legend">
        <Skeleton className="h-2.5 w-36" />
      </div>
    </section>
  );
}

/**
 * The profile's posting activity, given the data the route loader sent with the page. Nothing when the person has not
 * posted in the window (decided on the server, so nothing appears or vanishes after paint).
 */
export function ProfileActivity({ userId, activity }: { userId: string; activity: Activity }) {
  if (activity.total === 0) return null;
  return (
    <div className="lq-activity-slot">
      <ArrivalSuspense fallback={<ProfileActivityHeatmapSkeleton activity={activity} />}>
        <ProfileActivityHeatmap userId={userId} initial={activity} />
      </ArrivalSuspense>
    </div>
  );
}

/** The heatmap with no data from the loader (a client refetch of the profile): it fetches its own and may appear late. */
export function ProfileActivityFetched({ userId }: { userId: string }) {
  return (
    <div className="lq-activity-slot">
      <ArrivalSuspense>
        <ProfileActivityHeatmap userId={userId} />
      </ArrivalSuspense>
    </div>
  );
}
