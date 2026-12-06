/** WeeklyLabel — "Weekly" or "Weekly · until 30 Mar 2027" on a weekly party's row and page (s17-11). */
import { useTranslation } from 'react-i18next';
import { Repeat } from 'lucide-react';
import type { PartyDTO } from '@/lib/rmhtube/parties.contract';
import { formatUntilDay } from './party-format';

export default function WeeklyLabel({ party, locale }: { party: PartyDTO; locale: string }) {
  const { t } = useTranslation('tube-weekly');
  if (!party.repeatWeekly) return null;
  return (
    <span className="flex items-center gap-1">
      <Repeat className="h-3 w-3 shrink-0" aria-hidden />
      {party.repeatUntil
        ? t('weekly-until', {
            defaultValue: 'Weekly · until {{date}}',
            date: formatUntilDay(party.repeatUntil, party.repeatTz, locale),
          })
        : t('weekly', {
            defaultValue: 'Weekly',
          })}
    </span>
  );
}
