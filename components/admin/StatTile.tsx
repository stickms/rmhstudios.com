import type { ComponentType, ReactNode } from 'react';
import { useArrival } from '@/components/ui/arrive';
import { SkeletonText } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

/**
 * A ledger of headline numbers: two columns on a phone, four from `sm`. Each
 * tile hangs from its own top rule, so a row of tiles reads as one ruled line
 * however many lines a label or hint wraps to (R3: rules, not boxes).
 */
export function StatGrid({ className, children }: { className?: string; children: ReactNode }) {
  return <div className={cn('grid grid-cols-2 gap-x-4 sm:grid-cols-4 sm:gap-x-6', className)}>{children}</div>;
}

/**
 * One headline number on an admin dashboard: label, value, optional hint.
 * Replaces the private `Stat` copies in analytics, economy and the bots page.
 *
 * `icon` stays in the API so call sites compile; like `EmptyState`, it is not
 * drawn. The label says what the number is, and the glyph cost a phone the
 * width that truncated the label ("Coins in circulati…").
 *
 * `loading`: the number has not arrived. The label (and the hint, when it is
 * static) is chrome and draws for real; only the value is a placeholder, one
 * `t-heading` line box, so the tile is its loaded height from the first frame.
 * Pass `hintLoading` when the hint itself comes with the data.
 */
export function StatTile({
  label,
  value,
  hint,
  tone,
  loading = false,
  hintLoading = false,
  className,
}: {
  label: string;
  value?: ReactNode;
  hint?: string;
  loading?: boolean;
  /** While loading, hold a `t-meta` line for a hint that comes with the data. */
  hintLoading?: boolean;
  icon?: ComponentType<{
    className?: string;
    'aria-hidden'?: boolean;
  }>;
  tone?: 'good' | 'bad';
  className?: string;
}) {
  const fmt = useLocaleFormat();
  // The value replaces a placeholder the reader saw: it fades in (M9); the label never moved, so it does not.
  const arrival = useArrival(!loading);
  const toneClass = tone === 'good' ? 'text-site-success' : tone === 'bad' ? 'text-site-danger' : 'text-site-text';
  return (
    <div className={cn('min-w-0 border-t border-site-border py-3', className)}>
      <p className="t-label">{label}</p>
      {loading ? (
        <SkeletonText variant="t-heading" widths={['6ch']} className="mt-1" />
      ) : (
        <p className={cn('t-heading mt-1 break-words tabular-nums', toneClass, arrival)}>
          {typeof value === 'number' ? fmt.number(value) : value}
        </p>
      )}
      {hint ? (
        <p className="t-meta mt-1">{hint}</p>
      ) : loading && hintLoading ? (
        <SkeletonText variant="t-meta" widths={['10ch']} className="mt-1" />
      ) : null}
    </div>
  );
}
