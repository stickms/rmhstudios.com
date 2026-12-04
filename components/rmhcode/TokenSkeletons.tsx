/**
 * RMHCode's token panel while it waits. Light on purpose: the route draws `TokenGeneratorSkeleton` while the
 * `TokenGenerator` chunk downloads (and while the session resolves), so this imports nothing of the generator.
 *
 * Built from the real parts' geometry: the name field and the Generate button on one row, then the "Your Tokens" list's
 * rows (a 1px rule under each, `px-3 py-3`, a name line with its key glyph and a meta line). Still wells, no pulse
 * (Steel M6).
 */
import { useTranslation } from 'react-i18next';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/** The existing-tokens list's rows, in `TokenGenerator`'s row box. */
export function TokenRowsSkeleton({ rows = 2 }: { rows?: number }) {
  return (
    <div aria-hidden className="space-y-2">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="border-b border-site-border px-3 py-3">
          <SkeletonText variant="t-body" widths={[i % 2 ? '9rem' : '12rem']} className="text-sm" />
          <SkeletonText variant="t-meta" widths={['14rem']} className="mt-1 text-xs" />
        </div>
      ))}
    </div>
  );
}

/** The whole panel: the generate row, the list heading and its rows, with a status for assistive tech. */
export function TokenGeneratorSkeleton() {
  const { t } = useTranslation('c-rmhcode');
  return (
    <div role="status" aria-busy="true" className="space-y-6">
      <span className="sr-only">{t('tokens-loading', { defaultValue: 'Loading your CLI tokens…' })}</span>
      <div aria-hidden className="flex flex-wrap gap-3">
        {/* The row is as tall as the default button: 36px, 44px on a touch screen. */}
        <Skeleton className="h-9 min-w-0 flex-1 basis-48 pointer-coarse:h-11" />
        <Skeleton className="h-9 w-40 pointer-coarse:h-11" />
      </div>
      <div>
        <SkeletonText variant="t-label" widths={['6rem']} className="mb-3 text-sm" />
        <TokenRowsSkeleton />
      </div>
    </div>
  );
}
