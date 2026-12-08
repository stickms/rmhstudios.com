import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/**
 * One `FollowRow` before it arrives, in the row's own classes: the `border-b py-3` list item that wraps, the 44px
 * checkbox slot, the 40px avatar beside a `t-body` name over a `t-meta` handle line, the `t-meta` last-active line and one `sm`
 * button (36px, 44px on touch). Rules, not boxes.
 */
export function FollowRowSkeleton({ name = '40%' }: { name?: string }) {
  return (
    <li
      aria-hidden
      data-slot="follow-row-skeleton"
      className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-(--lq-rule) py-3"
    >
      <span className="-ms-3 grid size-11 shrink-0 place-items-center">
        <Skeleton className="size-5 rounded-site-sm" />
      </span>
      <div className="flex min-w-0 flex-1 basis-48 items-center gap-3">
        <Skeleton className="size-10 shrink-0 rounded-full" />
        <div className="min-w-0 flex-1">
          <SkeletonText variant="t-body" widths={[name]} />
          <SkeletonText variant="t-meta" widths={['30%']} />
        </div>
      </div>
      <SkeletonText variant="t-meta" widths={['5rem']} className="shrink-0" />
      <Skeleton className="h-9 w-24 shrink-0 rounded-site pointer-coarse:h-11" />
    </li>
  );
}

const NAME_WIDTHS = ['40%', '55%', '35%', '50%', '45%', '30%'];

/** A page of follow rows waiting to load; the caller owns the list's status line. */
export function FollowRowSkeletons({ count = 6 }: { count?: number }) {
  return (
    <>
      {Array.from({ length: count }, (_, i) => (
        <FollowRowSkeleton key={i} name={NAME_WIDTHS[i % NAME_WIDTHS.length]} />
      ))}
    </>
  );
}
