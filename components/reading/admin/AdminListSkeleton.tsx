import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/**
 * The reading admin's lists before they load, as rows of the real row's shape instead of a 128px block: a glossary
 * term (name, definition, the edit and delete icon slots) and a news story (title, summary, timeline link, delete
 * slot, then its linked-articles line). In its own module so the page's Suspense fallback can draw it without pulling
 * the panels in.
 */
export function GlossaryRowsSkeleton({ rows = 4 }: { rows?: number }) {
  return (
    <ul aria-hidden className="divide-y divide-site-border">
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="flex items-start gap-3 py-3">
          <div className="min-w-0 flex-1">
            <SkeletonText variant="t-body" widths={[i % 2 ? '7rem' : '10rem']} />
            <SkeletonText variant="t-body" lines={2} widths={['100%', i % 2 ? '45%' : '65%']} className="mt-1" />
          </div>
          <Skeleton className="size-8 shrink-0" />
          <Skeleton className="size-8 shrink-0" />
        </li>
      ))}
    </ul>
  );
}

export function StoryRowsSkeleton({ rows = 3 }: { rows?: number }) {
  return (
    <div aria-hidden className="space-y-3">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="space-y-3 border-t border-site-border pt-4 first:border-t-0 first:pt-0">
          <div className="flex items-start gap-2">
            <div className="min-w-0 flex-1">
              <SkeletonText variant="t-heading" widths={[i % 2 ? '12rem' : '16rem']} />
              <SkeletonText variant="t-body" lines={2} widths={['80%', '6rem']} />
            </div>
            <Skeleton className="size-8 shrink-0" />
          </div>
          <SkeletonText variant="t-body" widths={['11rem']} />
        </div>
      ))}
    </div>
  );
}
