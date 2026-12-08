import { useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { FeedAction } from '@/components/ui/feed-action';
import { SpineItem } from '@/components/ui/spine';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { api } from '@/lib/contract/client';
import { getQotdTodayApi } from '@/lib/posts-plus/qotd.contract';

interface Today {
  dayKey: string;
  text: string;
  answerCount: number;
  myAnswers: number;
}

const dismissKey = (dayKey: string) => `qotd-dismissed:${dayKey}`;

function wasDismissed(dayKey: string): boolean {
  try {
    return window.localStorage.getItem(dismissKey(dayKey)) === '1';
  } catch {
    return false;
  }
}

/**
 * X4 - the question-of-the-day card at the head of the home feed. Mounted by
 * QotdCardLazy once the page is idle, so it costs the first paint nothing. It
 * is dismissible for the day, and "Answer" opens the question's own page, where an
 * answer is an ordinary reply to the question post.
 */
export default function QotdCard() {
  const { t } = useTranslation('f-posts-plus');
  const [today, setToday] = useState<Today | null>(null);
  const [hidden, setHidden] = useState(false);
  // Steel M9: the card is fetched after idle and lands among posts already showing, so it fades in.
  const arrival = useArrival(!!today && !hidden);

  useEffect(() => {
    let cancelled = false;
    api(getQotdTodayApi, {
      retries: 0,
    })
      .then((d) => {
        if (cancelled) return;
        setToday(d);
        setHidden(wasDismissed(d.dayKey));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  if (!today || hidden) return null;

  const dismiss = () => {
    setHidden(true);
    try {
      window.localStorage.setItem(dismissKey(today.dayKey), '1');
    } catch {
      /* private mode: it just comes back next load */
    }
  };

  // The row reads like any post or announcement in the feed (FeedRow): a label, the question, a line of facts and one
  // underlined way in, all one link to the question's page, where an answer is a reply. The only other control is the
  // one that does something else: hiding it for the day.
  const answered = today.myAnswers > 0;
  const cta = answered
    ? t('qotd-see-replies', { defaultValue: 'See the replies' })
    : today.answerCount > 0
      ? t('qotd-answer', { defaultValue: 'Answer' })
      : t('qotd-be-first', { defaultValue: 'Be the first to answer' });
  return (
    <SpineItem as="article" className={cn('lq-qotd', arrival)}>
      <Link to="/qotd" className="block">
        <span className="t-meta block">{t('qotd-card-label', { defaultValue: 'Question of the day' })}</span>
        <h3 className="t-heading mt-1">{today.text}</h3>
        <p className="t-body mt-1 text-site-text-muted">
          {t('qotd-answer-count', {
            count: Number(today.answerCount),
            defaultValue_one: '{{n}} answer',
            defaultValue: '{{n}} answers',
            n: today.answerCount,
          })}
          {answered ? ` · ${t('qotd-answered', { defaultValue: 'You answered today' })}` : ''}
        </p>
        <span className="t-body mt-1 block font-medium underline">{cta}</span>
      </Link>
      <div className="mt-2">
        <FeedAction onClick={dismiss}>{t('qotd-dismiss', { defaultValue: "Hide today's question" })}</FeedAction>
      </div>
    </SpineItem>
  );
}
