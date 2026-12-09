import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { SpineItem } from '@/components/ui/spine';

/**
 * One home-feed post (`FeedRow`) before it arrives, in the post's final geometry (Meniscus): the same `lq-post` item and
 * `lq-post__link` grid, a 40px round avatar in the inline-start column, the byline (`lq-post__by`), the text's line
 * boxes at 17/28 (`lq-post__body`), and the action row in the row's own `.feed-actions` under the text column. Still
 * pool-2 capsules: nothing shimmers. Built from the real row's classes on purpose: change `FeedRow`'s rhythm and this
 * follows, so the column does not slide when the posts land.
 */
export function FeedRowSkeleton({ lines = 3 }: { lines?: number }) {
  return (
    <SpineItem aria-hidden data-slot="feed-row-skeleton" className="lq-post">
      <div className="lq-post__link">
        <span className="lq-post__ava">
          <Skeleton className="size-10 rounded-full" />
        </span>
        <div className="lq-post__main">
          <span className="lq-post__by">
            <SkeletonText variant="t-body" widths={['9rem']} />
          </span>
          <SkeletonText variant="t-post" lines={lines} className="lq-post__body" />
        </div>
      </div>
      <div className="lq-post__tail">
        <div className="feed-actions">
          {/* Reply, like, repost: an icon and a count each. */}
          <Skeleton className="h-4 w-9" />
          <Skeleton className="h-4 w-9" />
          <Skeleton className="h-4 w-9" />
        </div>
      </div>
    </SpineItem>
  );
}
