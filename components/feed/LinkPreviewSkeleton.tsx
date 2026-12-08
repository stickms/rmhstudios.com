import type { Ref } from 'react';
import { SkeletonText } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

/**
 * A link card before its page is read: the words-only card's own pool (`lq-link`, LinkPreview), with host, title and a
 * description line. Most links unfurl to that card, so they land without moving the row; a page with an `og:image`
 * still grows into the pictured card, because the post does not know that before the page is read. Its own module, so
 * the feed row's Suspense fallback does not pull in the card's code.
 */
export function LinkPreviewSkeleton({ className, ref }: { className?: string; ref?: Ref<HTMLElement> }) {
  // A `figure`: Preflight zeroes its margins.
  return (
    <figure ref={ref} aria-hidden data-slot="link-preview-skeleton" className={cn('lq-link', className)}>
      <span className="lq-link__text">
        <SkeletonText variant="t-meta" widths={['30%']} />
        <SkeletonText variant="t-body" widths={['70%']} className="mt-0.5" />
        <SkeletonText variant="t-body" widths={['90%']} className="mt-0.5" />
      </span>
    </figure>
  );
}
