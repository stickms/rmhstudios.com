import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

/**
 * A person row in a dialog's list (followers and following, likes and reposts, quotes, forward targets) before it
 * arrives: the rows' own `px-5 py-3` on a `border-site-border/50` rule, the 40px avatar, a `text-sm` name line and a
 * `text-xs` handle line (each one line box tall, so the row is the real row's height), and the Follow button's slot
 * when the real rows have one. The rows used to be a spinner the dialog grew away from.
 */
export function UserRowSkeleton({
  action = false,
  avatar = 'md',
  className,
}: {
  /** The real rows end in a button (Follow): reserve it. */
  action?: boolean;
  /** The avatar: `md` 40px (the default), `sm` 32px for the compact member rows. */
  avatar?: 'md' | 'sm';
  /** The real row's padding and rule, when they differ from the dialog default. */
  className?: string;
}) {
  return (
    <div
      aria-hidden
      data-slot="user-row-skeleton"
      className={cn('flex items-center gap-3 border-b border-site-border/50 px-5 py-3', className)}
    >
      <Skeleton className={cn('shrink-0 rounded-full', avatar === 'sm' ? 'size-8' : 'size-10')} />
      <div className="min-w-0 flex-1">
        <div className="flex h-5 items-center">
          <Skeleton className="h-3 w-32 max-w-full" />
        </div>
        <div className="flex h-4 items-center">
          <Skeleton className="h-2.5 w-20 max-w-full" />
        </div>
      </div>
      {action ? <Skeleton className="h-8 w-20 shrink-0 rounded-site-sm" /> : null}
    </div>
  );
}

/**
 * A run of person rows: six for a first page (about one dialog's height), two at the end while a next page loads.
 * The caller puts one `LoadingStatus` beside it.
 */
export function UserRowSkeletons({
  count = 6,
  action,
  avatar,
  className,
}: {
  count?: number;
  action?: boolean;
  avatar?: 'md' | 'sm';
  className?: string;
}) {
  return (
    <>
      {Array.from({ length: count }, (_, i) => (
        <UserRowSkeleton key={i} action={action} avatar={avatar} className={className} />
      ))}
    </>
  );
}
