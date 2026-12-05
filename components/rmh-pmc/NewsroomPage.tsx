/**
 * RMH PMC newsroom index: a still-only hero, then the statements cleared for
 * release, newest first, as rows on 1px rules. Zero posts is an empty state.
 */
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { PageHero } from './shared';
import { NewsroomList } from './NewsroomList';
import { Still } from './motion/Still';

export function NewsroomPage({ posts }: { posts: PmcPostSummary[] }) {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <>
      <PageHero
        media="still-newsroom"
        title={t('newsroom-title', { defaultValue: 'Newsroom' })}
        line={t('newsroom-line', { defaultValue: 'Statements cleared for release. We get the last word.' })}
      />
      <section className="wrap sec newsroom">
        <NewsroomList posts={posts} />
      </section>
      <Still media="still-newsroom" ratio="21 / 9" />
    </>
  );
}

export default NewsroomPage;
