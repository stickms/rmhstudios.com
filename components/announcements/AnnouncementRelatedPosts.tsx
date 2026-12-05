import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { RMHarkCard } from '@/components/feed/RMHarkCard';
import { useArrival } from '@/components/ui/arrive';
import { Spine } from '@/components/ui/spine';
import { announcementRelatedPostsApi } from '@/lib/blog/announcement-related.contract';
import { apiQuery } from '@/lib/contract/client';
import { cn } from '@/lib/utils';

/**
 * The RMHarks related to a sitewide announcement (posts that link to it, bots' reactions to it, quotes of those), newest
 * first, as posts on a spine. Fetched after the page has painted; renders nothing while loading, when there are none,
 * or for a slug that is not an announcement (the endpoint answers 404). Used beside the discussion on /blog/$slug and
 * in the announcement dialog.
 */
export function AnnouncementRelatedPosts({ slug }: { slug: string }) {
  const { t } = useTranslation('feed');
  const { data } = useQuery({
    ...apiQuery(announcementRelatedPostsApi, { params: { slug } }),
    retry: false,
  });
  const items = data?.items ?? [];
  // Steel M9: the section arrives after the view painted, so it fades in.
  const arrival = useArrival(items.length > 0);
  if (items.length === 0) return null;

  return (
    <section aria-labelledby={`related-${slug}`} className={cn('border-t border-site-border pt-5', arrival)}>
      <h2 id={`related-${slug}`} className="t-heading">
        {t('related-posts', { defaultValue: 'Related posts' })}
        <span className="t-meta ms-2">{items.length}</span>
      </h2>
      <Spine className="mt-2">
        {items.map((item) => (
          <RMHarkCard key={item.id} item={item} />
        ))}
      </Spine>
    </section>
  );
}
