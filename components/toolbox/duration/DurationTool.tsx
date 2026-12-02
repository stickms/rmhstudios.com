import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { NumberField, LabeledInput } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { formatIsoDuration, fromSeconds, isApproximate, parseIsoDuration, totalSeconds, type DurationParts } from '@/lib/toolbox/duration';

type Side = 'iso' | 'seconds';

/** Two linked fields: an ISO 8601 duration and the same span in seconds. */
export function DurationTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [source, setSource] = useState<Side>('iso');
  const [text, setText] = useState('PT1H30M');

  const parts: DurationParts | null = source === 'iso' ? parseIsoDuration(text) : text.trim() !== '' && Number(text) >= 0 && Number.isFinite(Number(text)) ? fromSeconds(Number(text)) : null;
  const seconds = parts ? totalSeconds(parts) : Number.NaN;
  const iso = source === 'iso' ? text : parts ? formatIsoDuration(parts) : '';
  const secondsText = source === 'seconds' ? text : parts ? String(Number(seconds.toFixed(3))) : '';
  const invalid = text.trim() !== '' && !parts;
  const num = (n: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 3 }).format(n);

  const rows: [string, number][] = parts
    ? ([
        [t('duration-years', { defaultValue: 'Years' }), parts.years],
        [t('duration-months', { defaultValue: 'Months' }), parts.months],
        [t('duration-weeks', { defaultValue: 'Weeks' }), parts.weeks],
        [t('duration-days', { defaultValue: 'Days' }), parts.days],
        [t('duration-hours', { defaultValue: 'Hours' }), parts.hours],
        [t('duration-minutes', { defaultValue: 'Minutes' }), parts.minutes],
        [t('duration-seconds', { defaultValue: 'Seconds' }), parts.seconds],
      ] as [string, number][]).filter(([, v]) => v !== 0)
    : [];

  return (
    <ToolFrame slug="duration">
      <div className="grid gap-4 sm:grid-cols-2">
        <LabeledInput
          label={t('duration-iso', { defaultValue: 'ISO 8601 duration' })}
          value={iso}
          onChange={(v) => {
            setSource('iso');
            setText(v);
          }}
          mono
          placeholder="P1DT2H30M"
          invalid={source === 'iso' && invalid}
        />
        <NumberField
          label={t('duration-total-seconds', { defaultValue: 'Total seconds' })}
          value={secondsText}
          onChange={(v) => {
            setSource('seconds');
            setText(v);
          }}
          min={0}
          invalid={source === 'seconds' && invalid}
        />
      </div>
      {invalid && <FieldError>{source === 'iso' ? t('duration-error-iso', { defaultValue: 'Write it like P1DT2H30M, PT45S or P2W.' }) : t('duration-error-seconds', { defaultValue: 'Enter a number of seconds, zero or more.' })}</FieldError>}
      {parts && (
        <ToolSection title={t('duration-result', { defaultValue: 'In other units' })}>
          <div>
            {rows.length > 0 && rows.map(([label, v]) => <ResultRow key={label} label={label} value={num(v)} />)}
            <ResultRow label={t('duration-minutes-total', { defaultValue: 'Total minutes' })} value={num(seconds / 60)} action={<CopyButton value={String(seconds / 60)} />} />
            <ResultRow label={t('duration-hours-total', { defaultValue: 'Total hours' })} value={num(seconds / 3600)} action={<CopyButton value={String(seconds / 3600)} />} />
            <ResultRow label={t('duration-days-total', { defaultValue: 'Total days' })} value={num(seconds / 86_400)} action={<CopyButton value={String(seconds / 86_400)} />} />
            <ResultRow label={t('duration-ms-total', { defaultValue: 'Milliseconds' })} value={num(seconds * 1000)} action={<CopyButton value={String(Math.round(seconds * 1000))} />} />
          </div>
          {isApproximate(parts) && (
            <p className="t-meta">{t('duration-approx', { defaultValue: 'Years and months vary in length, so their totals are averages (a year is 365.2425 days).' })}</p>
          )}
        </ToolSection>
      )}
    </ToolFrame>
  );
}
