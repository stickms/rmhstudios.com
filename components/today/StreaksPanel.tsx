import { useRef, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { api } from '@/lib/contract/client';
import type { StreakHistoryView } from '@/lib/streak.contract';
import { dayKey, daysBetween } from '@/lib/streaks/kinds';
import { FREEZE_COST, MAX_FREEZE_TOKENS } from '@/lib/streaks/reward';
import { toast } from '@/lib/toast';
import { buyStreakFreezeApi } from '@/lib/today.contract';
import { refreshToday, streakQuery } from '@/lib/today.queries';
import { Numeral } from './Numeral';
import { StreakPiles } from './StreakPiles';
import { useCheckIn } from './use-check-in';
import { focusLost, useUtcDay } from './use-day';
import './today.css';

/** The Streaks tab: the run so far, every sheet behind it, and the freezes that cover a missed day. */
export function StreaksPanel() {
  const { t } = useTranslation('f-discovery');
  const query = useQuery(streakQuery());
  const arrival = useArrival(!query.isPending);
  if (query.isPending) return <div className="td-streaks td-streaks--pending" aria-busy="true" />;
  if (!query.data) {
    return (
      <EmptyState
        className={arrival}
        description={t('streak-load-failed', { defaultValue: 'Your streak did not load. Reload the page to try again.' })}
      />
    );
  }
  return (
    <div className={arrival}>
      <Streaks streak={query.data} />
    </div>
  );
}

function Streaks({ streak }: { streak: StreakHistoryView }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const refusalText = useRefusalText();
  const day = useUtcDay(dayKey());
  const { book, show } = useCheckIn(day, streak);
  const [busy, setBusy] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);

  const checkIn = async () => {
    setBusy(true);
    try {
      show(await book());
      focusLost(heading.current);
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('streak-check-in-failed', { defaultValue: 'That did not reach us. Try again.' }));
    } finally {
      setBusy(false);
    }
  };

  const earned = streak.days.reduce((sum, d) => (daysBetween(d.day, day) < 365 ? sum + d.coins : sum), 0);
  const facts = [
    { id: 'longest', label: t('streak-longest', { defaultValue: 'Longest run' }), value: streak.longest },
    { id: 'total', label: t('streak-total', { defaultValue: 'Days in all' }), value: streak.totalCheckIns },
    { id: 'earned', label: t('streak-earned', { defaultValue: 'Coins this year' }), value: earned },
  ];

  return (
    <div className="td-streaks">
      <section aria-labelledby="td-run-title">
        <div className="td-run">
          <h2 className="td-run__title" id="td-run-title" ref={heading} tabIndex={-1}>
            <Numeral className="td-count__number" text={fmt.number(streak.current)} />
            <span className="td-count__unit">
              {t('pad-in-a-row', {
                defaultValue_one: 'day in a row',
                defaultValue_other: 'days in a row',
                count: streak.current,
              })}
            </span>
          </h2>
          {!streak.checkedInToday && (
            <Button variant="primary" loading={busy} onClick={() => void checkIn()}>
              {t('pad-check-in', { defaultValue: 'Check in' })}
            </Button>
          )}
        </div>
        <StreakPiles streak={streak} />
      </section>
      <dl className="td-facts">
        {facts.map((f) => (
          <div key={f.id}>
            <dt className="t-label">{f.label}</dt>
            <dd>
              <Numeral text={fmt.number(f.value)} />
            </dd>
          </div>
        ))}
      </dl>
      <Freezes held={streak.freezeTokens} />
    </div>
  );
}

/** Freezes as blank sheets of glassine: each one stands in for a day you miss. */
function Freezes({ held }: { held: number }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const refusalText = useRefusalText();
  const queryClient = useQueryClient();
  const [buying, setBuying] = useState(false);
  const full = held >= MAX_FREEZE_TOKENS;

  const buy = async () => {
    setBuying(true);
    try {
      const { freezeTokens } = await api(buyStreakFreezeApi);
      queryClient.setQueryData(streakQuery().queryKey, (was: StreakHistoryView | undefined) =>
        was ? { ...was, freezeTokens } : was,
      );
      void refreshToday(queryClient);
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('freeze-buy-failed', { defaultValue: 'The freeze was not bought. Try again.' }));
    } finally {
      setBuying(false);
    }
  };

  return (
    <section className="td-freezes" aria-labelledby="td-freezes-title">
      <span className="td-freezes__sheets" aria-hidden="true">
        {Array.from({ length: MAX_FREEZE_TOKENS }, (_, i) => (
          <span key={i} data-held={i < held || undefined} />
        ))}
      </span>
      <div className="td-freezes__words">
        <h2 className="t-heading" id="td-freezes-title">
          {t('freezes-held', {
            defaultValue_one: '{{formatted}} freeze held',
            defaultValue_other: '{{formatted}} freezes held',
            count: held,
            formatted: fmt.number(held),
          })}
        </h2>
        <p className="t-body text-site-text-muted">
          {t('freezes-body', {
            defaultValue: 'A freeze covers one missed day, by itself. You can hold {{most}}.',
            most: fmt.number(MAX_FREEZE_TOKENS),
          })}
        </p>
      </div>
      {!full && (
        <Button loading={buying} onClick={() => void buy()}>
          {t('freezes-buy', { defaultValue: 'Buy for {{coins}}', coins: fmt.number(FREEZE_COST) })}
        </Button>
      )}
    </section>
  );
}
