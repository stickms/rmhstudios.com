import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { NumberField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import {
  MAX_SAVINGS_YEARS,
  projectSavings,
  requiredContribution,
  type Compounding,
} from '@/lib/toolbox/savings';

type Mode = 'grow' | 'goal';

export function SavingsTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [mode, setMode] = useState<Mode>('grow');
  const [initial, setInitial] = useState('5000');
  const [monthly, setMonthly] = useState('300');
  const [rate, setRate] = useState('6');
  const [years, setYears] = useState('20');
  const [target, setTarget] = useState('250000');
  const [compounding, setCompounding] = useState<Compounding>('monthly');
  const [inflation, setInflation] = useState('0');

  const base = {
    initial: Number(initial) || 0,
    annualRatePercent: Number(rate),
    years: Math.round(Number(years)),
    compounding,
    inflationPercent: Number(inflation) || 0,
  };
  const valid = Number.isFinite(base.annualRatePercent) && base.annualRatePercent >= 0 && base.years >= 1 && base.years <= MAX_SAVINGS_YEARS && base.initial >= 0;
  const money = (n: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(n);
  const money2 = (n: number) => new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n);

  const rows = valid && mode === 'grow' ? projectSavings({ ...base, monthly: Number(monthly) || 0 }) : [];
  const last = rows[rows.length - 1];
  const needed = valid && mode === 'goal' ? requiredContribution(Number(target), base) : Number.NaN;

  return (
    <ToolFrame slug="savings">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('savings-mode', { defaultValue: 'What to work out' })}
        tabs={[
          { id: 'grow', label: t('savings-tab-grow', { defaultValue: 'How much will I have' }) },
          { id: 'goal', label: t('savings-tab-goal', { defaultValue: 'How much to save a month' }) },
        ]}
      />
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField label={t('savings-initial', { defaultValue: 'Starting amount' })} value={initial} onChange={setInitial} min={0} />
        {mode === 'grow' ? (
          <NumberField label={t('savings-monthly', { defaultValue: 'Added each month' })} value={monthly} onChange={setMonthly} min={0} />
        ) : (
          <NumberField label={t('savings-target', { defaultValue: 'Goal' })} value={target} onChange={setTarget} min={0} />
        )}
        <NumberField label={t('savings-rate', { defaultValue: 'Yearly return (%)' })} value={rate} onChange={setRate} min={0} invalid={!Number.isFinite(base.annualRatePercent) || base.annualRatePercent < 0} />
        <NumberField label={t('savings-years', { defaultValue: 'Years' })} value={years} onChange={setYears} min={1} max={MAX_SAVINGS_YEARS} step="1" invalid={base.years < 1 || base.years > MAX_SAVINGS_YEARS} />
        <LabeledSelect
          label={t('savings-compounding', { defaultValue: 'Interest is added' })}
          value={compounding}
          onChange={setCompounding}
          options={[
            { value: 'yearly', label: t('savings-yearly', { defaultValue: 'Yearly' }) },
            { value: 'quarterly', label: t('savings-quarterly', { defaultValue: 'Quarterly' }) },
            { value: 'monthly', label: t('savings-monthly-compound', { defaultValue: 'Monthly' }) },
            { value: 'daily', label: t('savings-daily', { defaultValue: 'Daily' }) },
          ]}
        />
        <NumberField label={t('savings-inflation', { defaultValue: 'Yearly inflation (%)' })} value={inflation} onChange={setInflation} min={0} />
      </div>
      {!valid && (
        <FieldError>{t('savings-error', { defaultValue: 'Enter a return of zero or more and a term from 1 to {{max}} years.', max: MAX_SAVINGS_YEARS })}</FieldError>
      )}

      {mode === 'goal' && Number.isFinite(needed) && (
        <ToolSection title={t('savings-needed', { defaultValue: 'You need to save' })}>
          <p className="t-title font-mono" aria-live="polite">
            {needed <= 0 ? t('savings-already', { defaultValue: 'Nothing: your start already gets there' }) : t('savings-per-month', { defaultValue: '{{amount}} a month', amount: money2(needed) })}
          </p>
        </ToolSection>
      )}

      {last && (
        <>
          <ToolSection title={t('savings-result', { defaultValue: 'After {{years}} years', years: last.year })}>
            <p className="t-title font-mono" aria-live="polite">
              {money(last.balance)}
            </p>
            <div>
              <ResultRow label={t('savings-contributed', { defaultValue: 'You put in' })} value={money(last.contributions)} />
              <ResultRow label={t('savings-interest', { defaultValue: 'Interest earned' })} value={money(last.interest)} />
              {base.inflationPercent > 0 && (
                <ResultRow label={t('savings-real', { defaultValue: 'In today’s money' })} value={money(last.realBalance)} />
              )}
            </div>
          </ToolSection>
          <ToolSection title={t('savings-by-year', { defaultValue: 'Year by year' })}>
            <div className="overflow-x-auto">
              <table className="w-full border-collapse text-end font-mono text-sm">
                <thead>
                  <tr>
                    <th scope="col" className="t-label px-2 py-2 text-start">{t('savings-col-year', { defaultValue: 'Year' })}</th>
                    <th scope="col" className="t-label px-2 py-2">{t('savings-col-in', { defaultValue: 'Put in' })}</th>
                    <th scope="col" className="t-label px-2 py-2">{t('savings-col-interest', { defaultValue: 'Interest' })}</th>
                    <th scope="col" className="t-label px-2 py-2">{t('savings-col-balance', { defaultValue: 'Balance' })}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row) => (
                    <tr key={row.year} className="border-b border-site-border">
                      <td className="px-2 py-1.5 text-start">{row.year}</td>
                      <td className="px-2 py-1.5">{money(row.contributions)}</td>
                      <td className="px-2 py-1.5">{money(row.interest)}</td>
                      <td className="px-2 py-1.5">{money(row.balance)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </ToolSection>
        </>
      )}
    </ToolFrame>
  );
}
