/**
 * RepeatFields — the schedule and edit dialog's "Repeat weekly" switch and optional "Until" day (s17-11). Controlled:
 * the dialog owns the state and turns it into the request. The day is read in the host's zone and the server keeps
 * the party's wall-clock time in that zone across daylight saving.
 */
import { useTranslation } from 'react-i18next';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';

interface Props {
  weekly: boolean;
  onWeeklyChange: (weekly: boolean) => void;
  /** `YYYY-MM-DD`, or empty for "until I stop it". */
  untilDay: string;
  onUntilDayChange: (day: string) => void;
}

export default function RepeatFields({ weekly, onWeeklyChange, untilDay, onUntilDayChange }: Props) {
  const { t } = useTranslation('tube-weekly');
  return (
    <>
      <div className="flex items-center justify-between gap-3">
        <Label htmlFor="party-repeat">
          {t('field-repeat', {
            defaultValue: 'Repeat weekly',
          })}
        </Label>
        <Switch
          id="party-repeat"
          checked={weekly}
          onCheckedChange={onWeeklyChange}
          aria-label={t('field-repeat', {
            defaultValue: 'Repeat weekly',
          })}
        />
      </div>
      <p className="text-xs text-app-text-muted">
        {weekly
          ? t('repeat-on-hint', {
              defaultValue: 'Same time every week. People who are going stay going and are reminded each week.',
            })
          : t('repeat-off-hint', {
              defaultValue: 'One party, on the date above.',
            })}
      </p>
      {weekly && (
        <div className="space-y-2">
          <Label htmlFor="party-until">
            {t('field-until', {
              defaultValue: 'Until (optional)',
            })}
          </Label>
          <Input id="party-until" type="date" value={untilDay} onChange={(e) => onUntilDayChange(e.target.value)} />
          <p className="text-xs text-app-text-muted">
            {t('field-until-hint', {
              defaultValue:
                'The last day, in your time zone, up to a year ahead. Leave it empty to repeat until you stop it.',
            })}
          </p>
        </div>
      )}
    </>
  );
}
