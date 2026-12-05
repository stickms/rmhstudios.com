import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { Rise } from './motion/Rise';

/** Statements as rows on 1px rules, or the empty state. Shared by Home and the Newsroom. */
export function NewsroomList({ posts }: { posts: PmcPostSummary[] }) {
  const { t } = useTranslation('c-rmh-pmc');
  if (posts.length === 0) {
    return <p className="t-lede newsroom-empty">{t('newsroom-empty', { defaultValue: 'No statements cleared for release yet.' })}</p>;
  }
  return (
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
  );
}
