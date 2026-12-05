import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';

/**
 * One inbox row before it arrives (a conversation in `MessagesColumn`, a notification in `NotificationsColumn`), in the
 * rows' own classes: a `rule-row py-3.5` holding the 40px `InboxAvatar` beside `t-body` lines (the first one plain, the
 * rest `mt-0.5`, as the preview line is) and, for a notification, its `t-meta mt-1` time.
 */
export function InboxRowSkeleton({ lines, meta = false }: { lines: string[]; meta?: boolean }) {
  return (
    <div className="rule-row py-3.5" aria-hidden data-slot="inbox-row-skeleton">
      <div className="flex items-start gap-3">
        <Skeleton className="size-10 shrink-0 rounded-full" />
        <div className="min-w-0 flex-1">
          {lines.map((w, i) => (
            <SkeletonText key={i} variant="t-body" widths={[w]} className={i > 0 ? 'mt-0.5' : undefined} />
          ))}
          {meta ? <SkeletonText variant="t-meta" widths={['3rem']} className="mt-1" /> : null}
        </div>
      </div>
    </div>
  );
}

/** A conversation: the name over the last message. */
const CONVERSATION_LINES: string[][] = [
  ['35%', '70%'],
  ['28%', '55%'],
  ['40%', '80%'],
  ['32%', '60%'],
  ['38%', '75%'],
  ['30%', '50%'],
];

/** A notification: the summary, a quoted preview on every other row, then the time. */
const NOTIFICATION_LINES: string[][] = [
  ['75%'],
  ['65%', '90%', '40%'],
  ['80%'],
  ['60%', '85%'],
  ['70%'],
  ['55%', '80%', '35%'],
];

/**
 * A run of inbox rows waiting for their first page, with one translated status naming the wait (leave `label` out where
 * the column already has a live status line that says it). Six is roughly one viewport of rows; `count` is lower for a
 * page that is joining a list already on screen.
 */
export function InboxRowSkeletons({
  kind,
  label,
  count = 6,
}: {
  kind: 'conversation' | 'notification';
  label?: string;
  count?: number;
}) {
  const runs = kind === 'conversation' ? CONVERSATION_LINES : NOTIFICATION_LINES;
  return (
    <div aria-busy="true">
      {label ? <LoadingStatus label={label} /> : null}
      {Array.from({ length: count }, (_, i) => (
        <InboxRowSkeleton key={i} lines={runs[i % runs.length] ?? ['60%']} meta={kind === 'notification'} />
      ))}
    </div>
  );
}
