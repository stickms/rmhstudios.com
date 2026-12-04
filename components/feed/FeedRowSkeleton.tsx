import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { SpineItem } from '@/components/ui/spine';

/**
 * One home-feed post (`FeedRow`) before it arrives: the same spine item, the same 28px avatar beside a name line
 * (`t-body`) and a handle line (`t-meta`), three line boxes of `t-post`, and the action row in the row's own
 * `.feed-actions` class (its 10px gap above, its 28px between actions). The rows used to stop after the text, about
 * 27px short of every real post, so each one grew when the posts landed and the whole column slid down.
 *
 * Built from the real row's classes on purpose: change `FeedRow`'s rhythm and this follows.
 */
export function FeedRowSkeleton({ lines = 3 }: { lines?: number }) {
  return (
    <SpineItem aria-hidden data-slot="feed-row-skeleton">
      <div className="flex items-center gap-2.5">
        <Skeleton className="size-7 shrink-0 rounded-full" />
        <div className="min-w-0 flex-1">
          <SkeletonText variant="t-body" widths={['9rem']} />
          <SkeletonText variant="t-meta" widths={['6rem']} />
        </div>
      </div>
      <SkeletonText variant="t-post" lines={lines} className="mt-2" />
      <div className="feed-actions">
        {/* Like, repost, reply: an icon and a count each. */}
        <Skeleton className="h-4 w-9" />
        <Skeleton className="h-4 w-9" />
        <Skeleton className="h-4 w-9" />
      </div>
    </SpineItem>
  );
}
