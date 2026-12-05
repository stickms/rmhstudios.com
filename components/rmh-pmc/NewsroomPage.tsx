/**
 * RMH PMC newsroom index: a still-only hero, then the statements cleared for
 * release, newest first, as rows on 1px rules. Zero posts is an empty state.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { PageHero } from './shared';
import { Rise } from './motion/Rise';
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
        {posts.length === 0 ? (
          <p className="t-lede newsroom-empty">{t('newsroom-empty', { defaultValue: 'No statements cleared for release yet.' })}</p>
        ) : (
          <ol className="newsroom-list">
            {posts.map((post) => (
              <li key={post.slug} className="newsroom-row">
                <Rise>
                  <Link to={`/rmh-pmc/newsroom/${post.slug}` as '/rmh-pmc'} className="newsroom-link">
                    <time className="t-small newsroom-date" dateTime={post.date}>
                      {post.date}
                    </time>
                    <span className="newsroom-text">
                      <span className="t-heading newsroom-title link-draw">{post.title}</span>
                      {post.description ? <span className="t-body newsroom-desc">{post.description}</span> : null}
                    </span>
                  </Link>
                </Rise>
              </li>
            ))}
          </ol>
        )}
      </section>
      <Still media="still-newsroom" ratio="21 / 9" />
    </>
  );
}

export default NewsroomPage;
