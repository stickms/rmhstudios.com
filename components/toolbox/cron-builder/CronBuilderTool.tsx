import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NumberField, LabeledSelect } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { parseCron, nextRuns, type CronField } from '@/lib/toolbox/cron';
import { FIELD_LIMITS, buildCron, defaultChoice, type FieldChoice, type FieldMode } from '@/lib/toolbox/cron-build';

const FIELDS: readonly CronField[] = ['minute', 'hour', 'dayOfMonth', 'month', 'dayOfWeek'];

const initial = (): Record<CronField, FieldChoice> => ({
  minute: { ...defaultChoice('minute'), mode: 'list', values: [0] },
  hour: { ...defaultChoice('hour'), mode: 'list', values: [9] },
  dayOfMonth: defaultChoice('dayOfMonth'),
  month: defaultChoice('month'),
  dayOfWeek: { ...defaultChoice('dayOfWeek'), mode: 'range', from: 1, to: 5 },
});

export function CronBuilderTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [choices, setChoices] = useState(initial);
  const expression = buildCron(choices);
  const parsed = useMemo(() => parseCron(expression), [expression]);
  const runs = useMemo(() => (parsed.ok ? nextRuns(parsed.cron, new Date(), 5) : []), [parsed]);

  const fieldName = (f: CronField): string => {
    switch (f) {
      case 'minute':
        return t('cronb-minute', { defaultValue: 'Minute' });
      case 'hour':
        return t('cronb-hour', { defaultValue: 'Hour' });
      case 'dayOfMonth':
        return t('cronb-dom', { defaultValue: 'Day of the month' });
      case 'month':
        return t('cronb-month', { defaultValue: 'Month' });
      case 'dayOfWeek':
        return t('cronb-dow', { defaultValue: 'Day of the week (0 is Sunday)' });
    }
  };

  const set = (f: CronField, patch: Partial<FieldChoice>) => setChoices((prev) => ({ ...prev, [f]: { ...prev[f], ...patch } }));
  const PRESETS: { id: string; label: string; apply: () => Record<CronField, FieldChoice> }[] = [
    { id: 'every-5', label: t('cronb-preset-5', { defaultValue: 'Every 5 minutes' }), apply: () => ({ ...initial(), minute: { ...defaultChoice('minute'), mode: 'step', step: 5 }, hour: defaultChoice('hour'), dayOfWeek: defaultChoice('dayOfWeek') }) },
    { id: 'hourly', label: t('cronb-preset-hourly', { defaultValue: 'Every hour' }), apply: () => ({ ...initial(), hour: defaultChoice('hour'), dayOfWeek: defaultChoice('dayOfWeek') }) },
    { id: 'daily', label: t('cronb-preset-daily', { defaultValue: 'Every day at 9:00' }), apply: () => ({ ...initial(), dayOfWeek: defaultChoice('dayOfWeek') }) },
    { id: 'weekdays', label: t('cronb-preset-weekdays', { defaultValue: 'Weekdays at 9:00' }), apply: initial },
    { id: 'monthly', label: t('cronb-preset-monthly', { defaultValue: 'The 1st of each month at 9:00' }), apply: () => ({ ...initial(), dayOfMonth: { ...defaultChoice('dayOfMonth'), mode: 'list', values: [1] }, dayOfWeek: defaultChoice('dayOfWeek') }) },
  ];

  return (
    <ToolFrame slug="cron-builder">
      <LabeledSelect
        label={t('cronb-presets', { defaultValue: 'Start from' })}
        value=""
        onChange={(id) => {
          const preset = PRESETS.find((p) => p.id === id);
          if (preset) setChoices(preset.apply());
        }}
        options={[{ value: '', label: t('cronb-preset-none', { defaultValue: 'Choose a common schedule' }) }, ...PRESETS.map((p) => ({ value: p.id, label: p.label }))]}
      />
      {FIELDS.map((f) => {
        const c = choices[f];
        const { min, max } = FIELD_LIMITS[f];
        return (
          <ToolSection key={f} title={fieldName(f)}>
            <div className="grid gap-4 sm:grid-cols-2">
              <LabeledSelect
                label={t('cronb-mode', { defaultValue: 'Run' })}
                value={c.mode}
                onChange={(mode: FieldMode) => set(f, { mode })}
                options={[
                  { value: 'every', label: t('cronb-mode-every', { defaultValue: 'Every one' }) },
                  { value: 'step', label: t('cronb-mode-step', { defaultValue: 'Every N' }) },
                  { value: 'list', label: t('cronb-mode-list', { defaultValue: 'At specific values' }) },
                  { value: 'range', label: t('cronb-mode-range', { defaultValue: 'Within a range' }) },
                ]}
              />
              {c.mode === 'step' && <NumberField label={t('cronb-step', { defaultValue: 'Every how many' })} value={String(c.step)} onChange={(v) => set(f, { step: Number(v) || 1 })} min={1} max={max} step="1" />}
              {c.mode === 'list' && (
                <div className="flex flex-col gap-2">
                  <Label htmlFor={`cronb-${f}`}>{t('cronb-values', { defaultValue: 'Values, comma separated' })}</Label>
                  <Input
                    id={`cronb-${f}`}
                    value={c.values.join(',')}
                    onChange={(e) => set(f, { values: e.target.value.split(',').map((v) => Number(v.trim())).filter((v) => Number.isInteger(v)) })}
                    className="font-mono"
                    dir="ltr"
                    inputMode="numeric"
                    placeholder={`${min}–${max}`}
                  />
                </div>
              )}
              {c.mode === 'range' && (
                <div className="grid grid-cols-2 gap-4">
                  <NumberField label={t('cronb-from', { defaultValue: 'From' })} value={String(c.from)} onChange={(v) => set(f, { from: Number(v) })} min={min} max={max} step="1" />
                  <NumberField label={t('cronb-to', { defaultValue: 'To' })} value={String(c.to)} onChange={(v) => set(f, { to: Number(v) })} min={min} max={max} step="1" />
                </div>
              )}
            </div>
          </ToolSection>
        );
      })}
      <ToolSection title={t('cronb-result', { defaultValue: 'Cron expression' })} action={<CopyButton value={expression} />}>
        <p className="t-title font-mono" dir="ltr" aria-live="polite">
          {expression}
        </p>
        {runs.length > 0 && (
          <div>
            {runs.map((d, i) => (
              <ResultRow key={d.getTime()} label={i === 0 ? t('cronb-next', { defaultValue: 'Next runs' }) : ''} mono={false} value={new Intl.DateTimeFormat(locale, { dateStyle: 'full', timeStyle: 'short' }).format(d)} />
            ))}
          </div>
        )}
        <p className="t-body text-site-text-muted">
          <Link to="/tools/cron" className="hit-slop underline">
            {t('cronb-check-link', { defaultValue: 'Check an existing expression' })}
          </Link>
        </p>
      </ToolSection>
    </ToolFrame>
  );
}
