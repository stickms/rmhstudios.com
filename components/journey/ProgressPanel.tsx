import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { QuestList } from '@/components/today/QuestList';
import { useArrival } from '@/components/ui/arrive';
import { EmptyState } from '@/components/ui/empty-state';
import { battlepassQuery, progressSummaryQuery } from '@/lib/progress.queries';
import { LevelRings } from './LevelRings';
import { PassStrip } from './PassStrip';
import '@/components/today/today.css';
import './journey.css';

/** The Progress tab: the level, the season's tickets, and the quests that feed both. */
export function ProgressPanel() {
  const { t } = useTranslation('f-discovery');
  const progress = useQuery(progressSummaryQuery());
  const pass = useQuery(battlepassQuery());
  const [now] = useState(() => Date.now());
  const arrival = useArrival(!progress.isPending);
  if (progress.isPending) return <div className="td-today jy-progress--pending" aria-busy="true" />;
  if (!progress.data) {
    return (
      <EmptyState
        className={arrival}
        description={t('progress-load-failed', { defaultValue: 'Your progress did not load. Reload the page to try again.' })}
      />
    );
  }
  const { level, coins, quests } = progress.data;
  const daily = quests.filter((q) => q.period === 'daily');
  const weekly = quests.filter((q) => q.period === 'weekly');
  return (
    <div className={arrival}>
      <div className="td-today">
        <LevelRings level={level} coins={coins} />
        {pass.data && <PassStrip pass={pass.data} now={now} />}
        <div className="jy-quests">
          {daily.length > 0 && (
            <section aria-labelledby="jy-daily-title">
              <h2 className="t-heading" id="jy-daily-title">
                {t('quests-daily', { defaultValue: 'Quests for today' })}
              </h2>
              <QuestList quests={daily} xp />
            </section>
          )}
          {weekly.length > 0 && (
            <section aria-labelledby="jy-weekly-title">
              <h2 className="t-heading" id="jy-weekly-title">
                {t('quests-weekly', { defaultValue: 'Quests for the week' })}
              </h2>
              <QuestList quests={weekly} xp />
            </section>
          )}
        </div>
      </div>
    </div>
  );
}
