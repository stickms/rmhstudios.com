import { useState } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { NumberField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { formatHours, timecard, type Shift } from '@/lib/toolbox/timecard';

const blank = (): Shift => ({ start: '09:00', end: '17:00', breakMinutes: 30 });

export function TimecardTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [shifts, setShifts] = useState<Shift[]>([blank(), blank(), blank(), blank(), blank()]);
  const [rate, setRate] = useState('20');
  const [otAfter, setOtAfter] = useState('40');
  const [otMultiplier, setOtMultiplier] = useState('1.5');
  const card = timecard(shifts, { hourlyRate: Number(rate) || 0, overtimeAfterHours: Number(otAfter) || 0, overtimeMultiplier: Number(otMultiplier) || 1 });
  const money = (v: number) => new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v);
  const update = (i: number, patch: Partial<Shift>) => setShifts((prev) => prev.map((s, j) => (j === i ? { ...s, ...patch } : s)));

  return (
    <ToolFrame slug="timecard">
      <ToolSection
        title={t('tc-shifts', { defaultValue: 'Shifts' })}
        action={
          <Button variant="default" size="sm" onClick={() => setShifts([...shifts, blank()])}>
            <Plus aria-hidden />
            {t('tc-add', { defaultValue: 'Add a day' })}
          </Button>
        }
      >
        <ul>
          {shifts.map((s, i) => {
            const minutes = card.perShift[i];
            return (
              <li key={i} className="rule-row flex flex-wrap items-center gap-2 py-2">
                <span className="t-meta w-12 shrink-0">{t('tc-day', { defaultValue: 'Day {{n}}', n: i + 1 })}</span>
                <Input type="time" aria-label={t('tc-start', { defaultValue: 'Start, day {{n}}', n: i + 1 })} value={s.start} onChange={(e) => update(i, { start: e.target.value })} className="w-32" dir="ltr" />
                <Input type="time" aria-label={t('tc-end', { defaultValue: 'End, day {{n}}', n: i + 1 })} value={s.end} onChange={(e) => update(i, { end: e.target.value })} className="w-32" dir="ltr" />
                <Input
                  type="number"
                  inputMode="numeric"
                  min={0}
                  aria-label={t('tc-break', { defaultValue: 'Break in minutes, day {{n}}', n: i + 1 })}
                  value={String(s.breakMinutes)}
                  onChange={(e) => update(i, { breakMinutes: Number(e.target.value) || 0 })}
                  className="w-20"
                  dir="ltr"
                />
                <span className="font-mono text-sm" dir="ltr">
                  {minutes === null ? '—' : formatHours(minutes)}
                </span>
                <IconButton icon={Trash2} label={t('tc-remove', { defaultValue: 'Remove day {{n}}', n: i + 1 })} variant="ghost" onClick={() => setShifts(shifts.filter((_, j) => j !== i))} />
              </li>
            );
          })}
        </ul>
        <p className="t-meta">{t('tc-hint', { defaultValue: 'Start, end and break in minutes. An end before the start means the shift ran past midnight.' })}</p>
      </ToolSection>
      <ToolSection title={t('tc-pay', { defaultValue: 'Pay' })}>
        <div className="grid gap-4 sm:grid-cols-3">
          <NumberField label={t('tc-rate', { defaultValue: 'Hourly rate' })} value={rate} onChange={setRate} min={0} />
          <NumberField label={t('tc-ot-after', { defaultValue: 'Overtime after (hours, 0 for none)' })} value={otAfter} onChange={setOtAfter} min={0} />
          <NumberField label={t('tc-ot-multiplier', { defaultValue: 'Overtime multiplier' })} value={otMultiplier} onChange={setOtMultiplier} min={1} />
        </div>
      </ToolSection>
      <ToolSection title={t('tc-total', { defaultValue: 'Total' })}>
        <p className="t-title font-mono" aria-live="polite">
          {formatHours(card.totalMinutes)} <span className="t-body text-site-text-muted">{t('tc-hours', { defaultValue: 'hours' })}</span>
        </p>
        <div>
          <ResultRow label={t('tc-regular', { defaultValue: 'Regular' })} value={formatHours(card.regularMinutes)} />
          <ResultRow label={t('tc-overtime', { defaultValue: 'Overtime' })} value={formatHours(card.overtimeMinutes)} />
          <ResultRow label={t('tc-decimal', { defaultValue: 'In decimal hours' })} value={(card.totalMinutes / 60).toFixed(2)} />
          <ResultRow label={t('tc-earned', { defaultValue: 'Pay before tax' })} value={money(card.pay)} />
        </div>
      </ToolSection>
    </ToolFrame>
  );
}
