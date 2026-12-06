/**
 * RMH PMC article: the title in display type, the date in small data, the
 * description as the lede, the body in `.rmhp-article` prose. The body is plain
 * Markdown (no site `markdownComponents`), styled by the PMC sheet so the dark
 * palette is never fought by Steel's tokens.
 */
import ReactMarkdown from 'react-markdown';
import { useTranslation } from 'react-i18next';
import type { PmcPost } from '@/lib/rmh-pmc/newsroom';
import { Cta } from './shared';
import { Still } from './motion/Still';

export function ArticlePage({ post }: { post: PmcPost }) {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <>
      <header className="wrap article-head">
        <time className="t-small" dateTime={post.date}>
          {post.date}
        </time>
        <h1 className="t-section article-title">{post.title}</h1>
        {post.description ? <p className="t-lede">{post.description}</p> : null}
      </header>
      <Still media="pg-article" priority />
      <article className="wrap sec article-body">
        <div className="rmhp-article">
          {/* The page title is the one h1; a body heading `#` becomes an h2. */}
          <ReactMarkdown components={{ h1: 'h2' }}>{post.content}</ReactMarkdown>
        </div>
      </article>
      <div className="wrap article-foot">
        <Cta to="/rmh-pmc/operations" hash="statements" variant="line">
          {t('article-back-operations', { defaultValue: 'Back to operations' })}
        </Cta>
      </div>
    </>
  );
}

export default ArticlePage;
