import { useTranslation } from 'react-i18next';
import { PageLayout } from './PageLayout';
import { RMHarkCard } from './RMHarkCard';
import { Spine } from '@/components/ui/spine';
import type { FeedItem } from '@/lib/feed-types';
import '@/components/ui/orbit-page.css';

/**
 * Renders an authored thread as the author's posts, oldest first, as the home feed's cards (`.orbit-cards`,
 * components/ui/orbit-page.css) under a titled page. The page frame is `PageLayout`'s, so the route does not wrap this
 * in a second one.
 */
export function ThreadView({ items }: { items: FeedItem[] }) {
  const { t } = useTranslation('feed');
  return (
    <PageLayout
      title={t('thread-title', { defaultValue: 'Thread' })}
      backTo="/"
      backLabel={t('back', { defaultValue: 'Back' })}
      headerRight={
        <span className="t-meta">
          {t('thread-count', { count: Number(items.length), defaultValue_one: '{{n}} post', defaultValue: '{{n}} posts', n: items.length })}
        </span>
      }
    >
      <Spine className="orbit-cards">
        {items.map((item) => (
          <RMHarkCard key={item.id} item={item} />
        ))}
      </Spine>
    </PageLayout>
  );
}
