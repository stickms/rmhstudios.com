import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { useArrival } from '@/components/ui/arrive';
import { api } from '@/lib/contract/client';
import { exploreApi } from '@/lib/discovery/explore.contract';
import { marginExploreKey } from '@/lib/discovery/margin-query';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { cn } from '@/lib/utils';

/**
 * Trending as a row of pool chips under the home composer (Meniscus, spec decision 9), for the widths where the margin
 * is folded away (below 1280px; the margin's own list shows from there up). It reads the margin's cached Explore query,
 * so the two never disagree, and it asks only below 1280px, where the row can show: at 1280 and up the margin already
 * holds the answer. Cost: one cached Explore request per session on a phone or tablet, after idle. The row scrolls
 * sideways and fades out at its inline end, so a cut-off chip reads as "more this way". Nothing at all when nothing
 * is trending.
 */
export default function TrendingChips() {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const { data: session, isPending } = useSession();
  const folded = useMediaQuery('(max-width: 1279.98px)');
  const { data } = useQuery({
    queryKey: marginExploreKey(session?.user?.id),
    queryFn: ({ signal }) => api(exploreApi, { signal }),
    enabled: !isPending && folded,
    staleTime: 5 * 60_000,
    retry: false,
  });
  const tags = data?.trendingTags?.slice(0, 8) ?? [];
  const arrival = useArrival(tags.length > 0);
  if (!folded || tags.length === 0) return null;
  return (
    <nav className={cn('lq-chips', arrival)} aria-label={t('trending', { defaultValue: 'Trending' })}>
      <ul className="lq-chips__list">
        {tags.map((entry) => (
          <li key={entry.tag}>
            <Link to={`/tag/${entry.tag}` as string} className="lq-chip">
              <bdi className="lq-chip__tag">#{entry.tag}</bdi>
              <span className="lq-chip__count">{fmt.compact(entry.count)}</span>
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  );
}
