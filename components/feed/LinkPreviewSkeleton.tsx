import type { Ref } from 'react';
import { SkeletonText } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

/**
 * A link card before its page is read: the compact card's own frame (`LinkPreview`'s `min-h-20` bordered row, the
 * `w-20` icon tile behind its `border-e`, then host, title and a description line in `px-3 py-2.5`). Most links unfurl
 * to that card, so they land without moving the row; a page with an `og:image` still grows into the large card, because
 * the post does not know that before the page is read. Its own module, so the feed row's Suspense fallback does not pull
 * in the card's code.
 */
export function LinkPreviewSkeleton({ className, ref }: { className?: string; ref?: Ref<HTMLElement> }) {
  // A `figure`: the card is a picture in the Steel sense (S4), so its 1px border and radius are a picture's frame, not
  // a group box (lib/__tests__/steel-rules.test.ts). Preflight zeroes a figure's margins.
  return (
    <figure
      ref={ref}
      aria-hidden
      data-slot="link-preview-skeleton"
      className={cn('flex min-h-20 overflow-hidden rounded-site border border-site-border', className)}
    >
      <div className="w-20 shrink-0 border-e border-site-border bg-site-bg-subtle" />
      <div className="min-w-0 flex-1 px-3 py-2.5">
        <SkeletonText variant="t-meta" widths={['30%']} />
        <SkeletonText variant="t-body" widths={['70%']} className="mt-0.5" />
        <SkeletonText variant="t-body" widths={['90%']} className="mt-0.5" />
      </div>
    </figure>
  );
}
