import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { qotdArchiveQuery } from '@/lib/posts-plus/qotd.queries';
import { PageFrame } from '@/components/feed/PageLayout';
import { PostDetail, PostPagePending } from '@/components/feed/PostDetail';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { cn } from '@/lib/utils';
import { api } from '@/lib/contract/client';
import { getQotdThreadApi } from '@/lib/posts-plus/qotd.contract';

function formatDay(dayKey: string, locale?: string): string {
  return new Date(`${dayKey}T00:00:00Z`).toLocaleDateString(locale, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  });
}

/**
 * /qotd - the day's question is a real post by the Question of the Day account, so this page is that post's page:
 * the reply box, the replies, likes and reposts are the ordinary ones, and an answer is a reply. The last 30 days of
 * questions are listed under it; a past day's post is made (and its old answers copied in) the first time it is opened.
 */
export function QotdPage({ day }: { day?: string }) {
  const { t, i18n } = useTranslation('f-posts-plus');
  const queryClient = useQueryClient();
  // Seeded by the route loader. A failed fetch reads as an empty archive.
  const archiveQ = useQuery({ ...qotdArchiveQuery(), retry: false });
  const archive = archiveQ.data?.days ?? [];
  const threadQ = useQuery({
    queryKey: ['qotd', 'thread', day ?? 'today'],
    queryFn: () => api(getQotdThreadApi, { query: day ? { day } : {}, retries: 0 }),
    retry: false,
    staleTime: 30_000,
  });
  const thread = threadQ.data;
  const selectedKey = thread?.dayKey ?? day;

  return (
    <PageFrame>
      <h1 className="sr-only">{t('qotd-page-title', { defaultValue: 'Question of the day' })}</h1>
      {threadQ.isPending ? (
        // The post page's own frame with the post reserved, the same shape PostDetail keeps while the post's body loads,
        // so the wait for the day's thread and the wait for its post are one loading shape. Its root is 20's thread
        // surface, which the flyover may check while this is still showing (V-25).
        <PostPagePending />
      ) : thread ? (
        <PostDetail key={thread.postId} postId={thread.postId} />
      ) : (
        <EmptyState
          title={t('qotd-question-load-failed', { defaultValue: 'Could not load the question' })}
          action={
            <Button
              variant="default"
              onClick={() => void queryClient.invalidateQueries({ queryKey: ['qotd', 'thread'] })}
            >
              {t('retry', { defaultValue: 'Try again' })}
            </Button>
          }
        />
      )}

      {archive.length > 1 && (
        <section aria-labelledby="qotd-past" className="px-4 pt-6 pb-12">
          <h2 id="qotd-past" className="site-section-label mb-3">
            {t('qotd-past', { defaultValue: 'Past questions' })}
          </h2>
          <ul>
            {archive.map((d, i) => {
              if (i === 0) return null;
              return (
                <li key={d.dayKey} className="rule-row">
                  <Link
                    to="/qotd"
                    search={{ day: d.dayKey }}
                    aria-current={selectedKey === d.dayKey ? 'true' : undefined}
                    className={cn(
                      'row-hover flex items-baseline gap-3 py-3',
                      selectedKey === d.dayKey && 'font-semibold',
                    )}
                  >
                    <span className="w-20 shrink-0 text-xs text-site-text-muted">
                      {formatDay(d.dayKey, i18n.language)}
                    </span>
                    <span className="min-w-0 flex-1 text-sm text-site-text">{d.text}</span>
                    <span className="shrink-0 text-xs text-site-text-muted">
                      {t('qotd-answer-count', {
                        count: Number(d.answerCount),
                        defaultValue_one: '{{n}} answer',
                        defaultValue: '{{n}} answers',
                        n: d.answerCount,
                      })}
                    </span>
                  </Link>
                </li>
              );
            })}
          </ul>
        </section>
      )}
    </PageFrame>
  );
}
