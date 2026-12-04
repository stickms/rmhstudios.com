import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { Spine, SpineItem } from '@/components/ui/spine';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';

/**
 * A conversation's messages before they arrive (a DM's `MessageRow`s, a group's `GroupMessageRow`s), drawn inside
 * `.conversation__thread` in the rows' own shape: theirs hang on the spine with a dot (`spine-item--tight`, a `t-body`
 * text and a `t-meta mt-1` time under it), yours sit at the end without a dot in a bubble's footprint (`t-body` plus the
 * bubble's 8px block padding). Bottom aligned, because a thread opens at its newest message.
 */
const BUBBLES: { mine: boolean; widths: string[] }[] = [
  { mine: false, widths: ['55%'] },
  { mine: true, widths: ['40%'] },
  { mine: false, widths: ['70%', '45%'] },
  { mine: true, widths: ['50%'] },
  { mine: false, widths: ['35%'] },
];

export function ConversationThreadSkeleton({ label }: { label: string }) {
  return (
    <div className="flex min-h-full flex-col justify-end" aria-busy="true">
      <LoadingStatus label={label} />
      <Spine aria-hidden>
        {BUBBLES.map((b, i) =>
          b.mine ? (
            <SpineItem key={i} dot={false} className="spine-item--tight">
              <div className="conversation__mine">
                <Skeleton className="t-body h-[calc(1lh+16px)] rounded-site" style={{ inlineSize: b.widths[0] }} />
                <SkeletonText variant="t-meta" widths={['3rem']} className="mt-1" />
              </div>
            </SpineItem>
          ) : (
            <SpineItem key={i} className="spine-item--tight">
              <SkeletonText variant="t-body" lines={b.widths.length} widths={b.widths} />
              <SkeletonText variant="t-meta" widths={['3rem']} className="mt-1" />
            </SpineItem>
          ),
        )}
      </Spine>
    </div>
  );
}
