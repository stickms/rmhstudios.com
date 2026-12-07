import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { SpineItem } from '@/components/ui/spine';

/**
 * One `RMHarkCard` (the post row on the profile, tag, community, series and saved pages) before it arrives, built from
 * the card's own classes and slots: a spine item, the 40px avatar (`UserAvatar size md`) and one `t-body` header line
 * (name, handle, time) in `post-anatomy`, with the text in `t-post mt-1` and the action row (`.feed-actions`) in
 * `post-main`, which the editions sheet sets under the name line. Change the card's rhythm and change this with it.
 */
export function RMHarkCardSkeleton({ lines = 3, media = false }: { lines?: number; media?: boolean }) {
  return (
    <SpineItem aria-hidden data-slot="rmhark-card-skeleton">
      <div data-slot="post-anatomy" className="flex gap-3">
        <Skeleton className="size-10 shrink-0 rounded-full" />
        <div data-slot="post-main" className="min-w-0 flex-1">
          <SkeletonText variant="t-body" widths={['14rem']} />
          <SkeletonText variant="t-post" lines={lines} className="mt-1" />
          {media ? <Skeleton className="mt-3 aspect-video w-full rounded-site" /> : null}
          <div className="feed-actions">
            {/* Like, repost, reply: an icon and a count each. */}
            <Skeleton className="h-4 w-9" />
            <Skeleton className="h-4 w-9" />
            <Skeleton className="h-4 w-9" />
          </div>
        </div>
      </div>
    </SpineItem>
  );
}

/** Line counts for a run of placeholder cards, so a column of them has a ragged rhythm like real posts. */
const RUN_LINES = [3, 2, 4, 2, 3, 1];

/**
 * A run of card placeholders for a list that is waiting for its first page. Fragment: the caller owns the `Spine` the
 * items hang on and the `LoadingStatus` that names the wait. Four is roughly one viewport of cards.
 */
export function RMHarkCardSkeletons({ count = 4 }: { count?: number }) {
  return (
    <>
      {Array.from({ length: count }, (_, i) => (
        <RMHarkCardSkeleton key={i} lines={RUN_LINES[i % RUN_LINES.length]} media={i === 1} />
      ))}
    </>
  );
}

/**
 * A `VirtualPostList`'s first page before it arrives (tag, community and series pages): card placeholders at the column's
 * edge, as the list's rows are (no gutter of their own, S13), with one translated status naming the wait.
 */
export function VirtualPostListSkeleton({ count = 4, label }: { count?: number; label: string }) {
  return (
    <div aria-busy="true" className="w-full">
      <span role="status" className="sr-only">
        {label}
      </span>
      {Array.from({ length: count }, (_, i) => (
        <RMHarkCardSkeleton key={i} lines={RUN_LINES[i % RUN_LINES.length]} media={i === 1} />
      ))}
    </div>
  );
}

/**
 * A spine station (`SpineStation`, a `t-label` heading with a hollow dot) whose words are still on their way. `numbered`
 * when the station it stands for is (a profile's periods), so the number and hairline are there before the words and
 * nothing changes but the words when they land.
 */
export function SpineStationSkeleton({ width = '5rem', numbered }: { width?: string; numbered?: boolean }) {
  return (
    <div
      className="spine-station t-label"
      aria-hidden
      data-slot="spine-station-skeleton"
      data-numbered={numbered ? '' : undefined}
    >
      <SkeletonText variant="t-label" widths={[width]} />
    </div>
  );
}
