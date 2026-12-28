import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Circle, CircleCheck } from 'lucide-react';
import { useSession } from '@/components/session/session-context';
import { useArrival } from '@/components/ui/arrive';
import { useIdleReady } from '@/hooks/useIdleReady';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { api } from '@/lib/contract/client';
import { getTodayApi } from '@/lib/today.contract';
import { MarginListsReserve } from './MarginListsReserve';
import { MarginSection } from './MarginSection';
import { useRememberMarginLists } from './margin-lists-memory';

/**
 * What a member can still do today, one line each: the check-in, the coin wheel, the next daily puzzle, the daily
 * quests. A done row has a check in the signal and quiet words, and says "Done" to a screen reader, so the state is
 * never colour alone. Nothing for a signed-out visitor, and nothing if the day cannot be read. One request a member,
 * after idle, kept five minutes and read again when they come back to the tab.
 */
export function MarginToday() {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const idle = useIdleReady();
  const { data: session, isPending } = useSession();
  const viewerId = session?.user?.id;
  // A self-excluded member does not see the wheel (W8).
  const riskHidden = useRiskSurfacesHidden();
  const { data, isError } = useQuery({
    queryKey: ['shell-margin-today', viewerId],
    queryFn: ({ signal }) => api(getTodayApi, { signal }),
    enabled: idle && !!viewerId,
    staleTime: 5 * 60_000,
    refetchOnWindowFocus: true,
    retry: false,
  });
  const arrival = useArrival(!!data);
  const next = data?.puzzles.find((puzzle) => !puzzle.done);
  const solved = data?.puzzles.filter((puzzle) => puzzle.done).length ?? 0;
  const rows = data
    ? [
        {
          id: 'check-in',
          to: '/progress?tab=today',
          done: data.streak.checkedInToday,
          label: t('margin-today-check-in', { defaultValue: 'Check in' }),
          meta:
            data.streak.current > 0
              ? t('margin-today-streak', {
                  count: data.streak.current,
                  formatted: fmt.number(data.streak.current),
                  defaultValue_one: '{{formatted}} day',
                  defaultValue_other: '{{formatted}} days',
                })
              : null,
        },
        ...(riskHidden
          ? []
          : [
              {
                id: 'wheel',
                to: '/progress?tab=today#wheel',
                done: data.wheel.spunToday,
                label: t('margin-today-wheel', { defaultValue: 'Coin wheel' }),
                meta: null,
              },
            ]),
        {
          id: 'puzzles',
          to: next ? `/daily/${next.mode}` : '/daily',
          done: !next,
          label: t('margin-today-puzzles', { defaultValue: 'Daily puzzles' }),
          meta: `${fmt.number(solved)}/${fmt.number(data.puzzles.length)}`,
        },
        {
          id: 'quests',
          to: '/progress?tab=today',
          done: data.quests.completed >= data.quests.total,
          label: t('margin-today-quests', { defaultValue: 'Daily quests' }),
          meta: `${fmt.number(data.quests.completed)}/${fmt.number(data.quests.total)}`,
        },
      ]
    : [];
  const settled = !!data || (!isPending && !viewerId);
  useRememberMarginLists(settled, { today: rows.length });

  if (!viewerId && !isPending) return null;
  if (!data) return isError ? null : <MarginListsReserve only={['today']} />;
  return (
    <MarginSection title={t('today-title', { defaultValue: 'Today' })} to="/progress?tab=today">
      <ul className={arrival}>
        {rows.map((row) => (
          <li key={row.id}>
            <Link to={row.to as string} className="site-margin__row" data-done={row.done || undefined}>
              {row.done ? <CircleCheck aria-hidden /> : <Circle aria-hidden />}
              <span className="site-margin__row-title">{row.label}</span>
              {row.done && <span className="sr-only">{t('margin-today-done', { defaultValue: 'Done' })}</span>}
              {row.meta && <bdi className="site-margin__row-meta">{row.meta}</bdi>}
            </Link>
          </li>
        ))}
      </ul>
    </MarginSection>
  );
}
