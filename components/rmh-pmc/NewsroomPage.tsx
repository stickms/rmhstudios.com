/**
 * RMH PMC newsroom index: a still-only hero, then the statements cleared for
 * release, newest first, as rows on 1px rules. Zero posts is an empty state.
 */
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { ClosingBand, Cta, PageHero } from './shared';
import { NewsroomList } from './NewsroomList';

export function NewsroomPage({ posts }: { posts: PmcPostSummary[] }) {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <>
      <PageHero
        media="pg-newsroom"
        title={t('newsroom-title', { defaultValue: 'Newsroom' })}
        line={t('newsroom-line', { defaultValue: 'Statements cleared for release. We get the last word.' })}
      />
      <section className="wrap sec newsroom">
        <NewsroomList posts={posts} />
      </section>
      <ClosingBand line={t('company-line', { defaultValue: 'Peace through lethality. Order through strength. RMH PMC.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
    </>
  );
}

export default NewsroomPage;
