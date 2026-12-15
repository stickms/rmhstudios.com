import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { RMHarkCard } from './RMHarkCard';
import { useArrival } from '@/components/ui/arrive';
import type { FeedItem } from '@/lib/feed-types';
import { similarPostsApi } from '@/lib/feed/rmhark-actions.contract';
import { api } from '@/lib/contract/client';

/** Topically similar posts ("more like this"), shown under a post. */
export function RelatedPosts({ postId }: { postId: string }) {
  const { t } = useTranslation('feed');
  const [items, setItems] = useState<FeedItem[]>([]);

  useEffect(() => {
    let active = true;
    api(similarPostsApi, { params: { id: postId } })
      .then((d) => active && setItems(d.items ?? []))
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [postId]);

  // Steel M9: fetched after the post has painted, the section lands at the end of the thread and fades in.
  const arrival = useArrival(items.length > 0);
  const headingId = useId();
  if (items.length === 0) return null;

  // The post page's section head, then the posts as the home feed's cards (components/ui/orbit-page.css, `.orbit-cards`).
  return (
    <section
      aria-labelledby={headingId}
      className={arrival ? 'orbit-section orbit-cards arrive' : 'orbit-section orbit-cards'}
    >
      <div className="orbit-section__head">
        <h2 id={headingId} className="orbit-section__title">
          {t('related-posts', { defaultValue: 'Related posts' })}
        </h2>
      </div>
      {items.map((item) => (
        <RMHarkCard key={item.id} item={item} />
      ))}
    </section>
  );
}
