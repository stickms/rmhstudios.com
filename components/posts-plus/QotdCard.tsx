import { useEffect, useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { FeedAction } from '@/components/ui/feed-action';
import { SpineItem } from '@/components/ui/spine';
import { useArrival } from '@/components/ui/arrive';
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
  const navigate = useNavigate();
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

  // The question is a post: answering is replying on its page.
  const answer = () => {
    void navigate({
      to: '/qotd',
    });
  };

  // A dotless spine item (P3): a prompt, not a post. Plain words and a text link; nothing is boxed, tinted or coloured.
  return (
    <SpineItem
      as="section"
      dot={false}
      className={arrival}
      aria-label={t('qotd-card-label', {
        defaultValue: 'Question of the day',
      })}
    >
      <p className="t-label">
        {t('qotd-card-label', {
          defaultValue: 'Question of the day',
        })}
      </p>
      <p className="t-post mt-1 font-medium">{today.text}</p>
      <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1">
        <Button size="sm" variant="default" onClick={answer}>
          {t('qotd-answer', {
            defaultValue: 'Answer',
          })}
        </Button>
        <Link to="/qotd" className="t-body text-site-text-muted underline hover:text-site-text">
          {today.answerCount > 0
            ? t('qotd-see-answers', {
                count: Number(today.answerCount),
                defaultValue_one: 'See all {{n}} answer',
                defaultValue: 'See all {{n}} answers',
                n: today.answerCount,
              })
            : t('qotd-be-first', {
                defaultValue: 'Be the first to answer',
              })}
        </Link>
        {today.myAnswers > 0 && (
          <span className="t-body font-semibold">
            {t('qotd-answered', {
              defaultValue: 'You answered today',
            })}
          </span>
        )}
        <FeedAction onClick={dismiss}>
          {t('qotd-dismiss', {
            defaultValue: "Hide today's question",
          })}
        </FeedAction>
      </div>
    </SpineItem>
  );
}
