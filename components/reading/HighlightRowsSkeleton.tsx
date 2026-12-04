import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/**
 * Highlights before they load, as rows of the real row's shape instead of one 160px block.
 *
 * - `variant="list"` is "My reading"'s Highlights tab (`MyHighlightsPanel`): a `rule-row py-5` with the source's kind
 *   (12px), its title, the quote on the accent rule (two lines) and the meta line.
 * - `variant="notebook"` is the Notebook (`HighlightsNotebook`): a `py-4` row on a rule with its checkbox, the quote in
 *   `t-prose` on a hairline, and the meta line.
 *
 * In its own module so the lazy panels' Suspense fallback (MyReadingView) can draw it without pulling the panels in.
 */
export function HighlightRowsSkeleton({
  variant = 'list',
  rows = 3,
}: {
  variant?: 'list' | 'notebook';
  rows?: number;
}) {
  if (variant === 'notebook') {
    return (
      <ul aria-hidden>
        {Array.from({ length: rows }, (_, i) => (
          <li key={i} className="flex items-start gap-3 border-b border-site-border py-4">
            <Skeleton className="mt-1.5 size-4 shrink-0" />
            <div className="min-w-0 flex-1 space-y-2">
              <div className="border-s border-site-border ps-3">
                <SkeletonText variant="t-prose" lines={2} widths={['100%', i % 2 ? '48%' : '70%']} />
              </div>
              <SkeletonText variant="t-meta" widths={['9rem']} />
            </div>
          </li>
        ))}
      </ul>
    );
  }
  return (
    <ul aria-hidden>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="rule-row py-5">
          <div className="min-w-0 space-y-1">
            <div className="flex h-4 items-center">
              <Skeleton className="h-2.5 w-14" />
            </div>
            <div className="flex h-6 items-center">
              <Skeleton className={i % 2 ? 'h-4 w-44' : 'h-4 w-60'} />
            </div>
            <div className="border-s-4 border-site-border ps-3">
              <div className="flex h-6 items-center">
                <Skeleton className="h-4 w-full" />
              </div>
              <div className="flex h-6 items-center">
                <Skeleton className={i % 2 ? 'h-4 w-1/2' : 'h-4 w-3/4'} />
              </div>
            </div>
            <SkeletonText variant="t-meta" widths={['7rem']} />
          </div>
        </li>
      ))}
    </ul>
  );
}
