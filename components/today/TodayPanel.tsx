import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/session/session-context';
import { useArrival } from '@/components/ui/arrive';
import type { DigestPayload } from '@/lib/discovery/schema';
import { progressSummaryQuery } from '@/lib/progress.queries';
import { streakQuery, todaySummaryQuery } from '@/lib/today.queries';
import { DayList } from './DayList';
import { DayPad } from './DayPad';
import { LastDay } from './LastDay';
import { useUtcDay } from './use-day';
import { WheelPanel } from './WheelPanel';
import './today.css';

/**
 * The Today tab of /progress: the check-in, the coin wheel, what is left of the day, and the last 24 hours on the site.
 * `first` is the UTC day the server rendered. Signed out, the pad, the wheel's odds and the digest are all there.
 */
export function TodayPanel({ first, digest }: { first: string; digest: DigestPayload | undefined }) {
  const { t } = useTranslation('f-discovery');
  const { data: session, isPending } = useSession();
  const member = !!session?.user;
  const day = useUtcDay(first);
  const streak = useQuery({ ...streakQuery(), enabled: member });
  const summary = useQuery({ ...todaySummaryQuery(), enabled: member });
  const progress = useQuery({ ...progressSummaryQuery(), enabled: member });

  const padReady = member ? !streak.isPending : !isPending;
  const padArrival = useArrival(padReady);
  const listArrival = useArrival(!!summary.data);
  const digestArrival = useArrival(!!digest);

  return (
    <div className="td-today">
      {padReady && (!member || streak.data) ? (
        <div className={padArrival}>
          <DayPad day={day} streak={streak.data ?? null} />
        </div>
      ) : padReady ? (
        <p className="t-body text-site-text-muted">
          {t('streak-load-failed', { defaultValue: 'Your streak did not load. Reload the page to try again.' })}
        </p>
      ) : (
        <div className="td-desk td-desk--pending" aria-busy="true" />
      )}
      <WheelPanel
        callbackURL="/progress?tab=today"
        pending={<div className="td-wheel td-wheel--pending" aria-busy="true" />}
      />
      {summary.data && (
        <div className={listArrival}>
          <DayList puzzles={summary.data.puzzles} quests={progress.data?.quests ?? []} />
        </div>
      )}
      {digest && (
        <div className={digestArrival}>
          <LastDay digest={digest} />
        </div>
      )}
    </div>
  );
}
