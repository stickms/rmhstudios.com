import { Skeleton } from '@/components/ui/skeleton';
import { DIRECTORY_LIST_CLASS } from '@/components/ui/directory-item';

/**
 * One `DirectoryItem` (components/ui/directory-item.tsx: communities, spaces) before it arrives, from the item's own
 * geometry: a `rule-row` holding `py-5`, the 56px tile, the `text-base` name line, two `text-sm` description lines
 * (`mt-0.5`, the description clamps at two) and the 20px `mt-2` facts line, each one line box tall.
 */
export function DirectoryItemSkeleton({ name = '40%' }: { name?: string }) {
  return (
    <li className="rule-row" aria-hidden data-slot="directory-item-skeleton">
      <div className="flex items-start gap-4 py-5">
        <Skeleton className="size-14 shrink-0 rounded-[var(--lq-squircle,26%)]" />
        <div className="min-w-0 flex-1">
          <div className="flex h-6 items-center">
            <Skeleton className="h-3.5 max-w-full" style={{ inlineSize: name }} />
          </div>
          <div className="mt-0.5">
            <div className="flex h-5 items-center">
              <Skeleton className="h-2.5 w-full" />
            </div>
            <div className="flex h-5 items-center">
              <Skeleton className="h-2.5 w-2/3" />
            </div>
          </div>
          <div className="mt-2 flex h-5 items-center gap-4">
            <Skeleton className="h-2.5 w-20" />
            <Skeleton className="h-2.5 w-16" />
          </div>
        </div>
      </div>
    </li>
  );
}

const NAMES = ['40%', '28%', '52%', '34%', '46%', '30%'];

/**
 * A first screen of directory items in the directory list's own `ul` (no gap, no inline padding: items on rules). The
 * caller puts one `LoadingStatus` beside it (a `ul` may only hold `li`s).
 */
export function DirectoryListSkeleton({ count = 6 }: { count?: number }) {
  return (
    <ul className={DIRECTORY_LIST_CLASS} aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <DirectoryItemSkeleton key={i} name={NAMES[i % NAMES.length]} />
      ))}
    </ul>
  );
}
