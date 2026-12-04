import { SkeletonText } from '@/components/ui/skeleton';
import { SpineItem } from '@/components/ui/spine';

/**
 * One search result (`SearchHitRow`, components/search/SearchHitRow.tsx) before it arrives: a spine item with no avatar
 * and no action row, holding the title line (`t-body`) with its kind beside it (`t-meta`), the subtitle (`t-meta`) and,
 * on every other row, the two-line snippet (`t-body mt-0.5`). Change the row's rhythm and change this with it.
 */
export function SearchHitRowSkeleton({ snippet = true, width = '40%' }: { snippet?: boolean; width?: string }) {
  return (
    <SpineItem aria-hidden data-slot="search-hit-skeleton">
      <SkeletonText variant="t-body" widths={[width]} />
      <SkeletonText variant="t-meta" widths={['25%']} />
      {snippet ? <SkeletonText variant="t-body" lines={2} widths={['96%', '70%']} className="mt-0.5" /> : null}
    </SpineItem>
  );
}

const WIDTHS = ['42%', '30%', '55%', '36%', '48%', '28%'];

/** A first screen of results (six rows, alternating with and without a snippet). Fragment: the caller owns the spine. */
export function SearchHitRowSkeletons({ count = 6 }: { count?: number }) {
  return (
    <>
      {Array.from({ length: count }, (_, i) => (
        <SearchHitRowSkeleton key={i} snippet={i % 2 === 0} width={WIDTHS[i % WIDTHS.length]} />
      ))}
    </>
  );
}
