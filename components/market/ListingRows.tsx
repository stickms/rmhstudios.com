/**
 * ListingRows — the Store's Cards and Products tabs: things other members sell,
 * as rows on 1px rules (R3), one `ListingView` per row whatever its kind.
 *
 * Each row is one link to the thing's own page, where it is bought (a card's
 * market page, a creator's storefront), so the money paths stay where they
 * are. The price is the one `CoinAmount`; the count says how many are on offer
 * (cards) or how many have sold (products).
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CoinAmount } from '@/components/shop/CoinAmount';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import type { ListingView } from '@/lib/listings/views';
import { cn } from '@/lib/utils';

export function ListingRows({
  rows,
  empty,
  loading = false,
}: {
  rows: ListingView[];
  /** What to say when nothing is on sale. */
  empty: string;
  /** The rows are still on their way: draw their shape, then fade them in when they land. */
  loading?: boolean;
}) {
  const { t } = useTranslation('site');
  const arrival = useArrival(!loading);
  if (loading) return <ListingRowsPending />;
  if (rows.length === 0) return <EmptyState title={empty} className={arrival} />;
  return (
    <ul data-slot="listing-rows" className={cn('border-t border-site-border', arrival)}>
      {rows.map((row) => (
        <li key={`${row.kind}:${row.id}`} className="border-b border-site-border">
          <Link
            to={row.href as string}
            {...(row.search ? { search: row.search } : {})}
            className="flex items-center gap-4 px-4 py-3 transition-[background-color] duration-site hover:bg-site-bg-subtle"
          >
            <span className="min-w-0 flex-1">
              <span className="t-body block truncate text-site-text">{row.title}</span>
              {row.detail && <span className="t-meta block truncate">{row.detail}</span>}
            </span>
            <span className="t-meta shrink-0">
              {row.kind === 'card'
                ? t('listing-rows-on-offer', { defaultValue: '{{n}} on offer', n: row.count })
                : t('listing-rows-sold', { defaultValue: '{{n}} sold', n: row.count })}
            </span>
            <CoinAmount amount={row.priceCoins} className="t-body text-site-text" />
          </Link>
        </li>
      ))}
    </ul>
  );
}

/** The rows' shape while a tab's listings load: the same rules and heights, so the answer lands without a shift. */
function ListingRowsPending({ count = 6 }: { count?: number }) {
  return (
    <ul data-slot="listing-rows" aria-hidden className="border-t border-site-border">
      {Array.from({ length: count }, (_, i) => (
        <li key={i} className="flex items-center gap-4 border-b border-site-border px-4 py-3">
          <span className="flex min-w-0 flex-1 flex-col gap-1.5">
            <Skeleton className="h-4 w-2/5" />
            <Skeleton className="h-3 w-1/4" />
          </span>
          <Skeleton className="h-3 w-14" />
          <Skeleton className="h-4 w-12" />
        </li>
      ))}
    </ul>
  );
}
