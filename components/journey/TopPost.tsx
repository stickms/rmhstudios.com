import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

/** The post of a week or a year that people liked most. */
export function TopPost({ post }: { post: { id: string; content: string; likeCount: number } }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  return (
    <section className="jy-post" aria-labelledby="jy-post-title">
      <h2 className="t-heading" id="jy-post-title">
        {t('top-post', { defaultValue: 'Your most liked post' })}
      </h2>
      <Link to={`/u/me/post/${post.id}` as string} className="td-lead">
        <span className="td-lead__words jy-post__words" dir="auto">
          {post.content || t('top-post-media', { defaultValue: 'A post without words' })}
        </span>
        <span className="t-meta">
          {t('top-post-likes', {
            defaultValue_one: '{{formatted}} like',
            defaultValue_other: '{{formatted}} likes',
            count: post.likeCount,
            formatted: fmt.number(post.likeCount),
          })}
        </span>
      </Link>
    </section>
  );
}
