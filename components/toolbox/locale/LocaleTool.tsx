import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { LabeledInput, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { ToolFrame } from '@/components/toolbox/ToolFrame';
import { FORMAT_KINDS, SHOWCASE_LOCALES, formatFor, localeNames, type FormatKind } from '@/lib/toolbox/locale-format';

export function LocaleTool() {
  const { t, i18n } = useTranslation('toolbox');
  const mine = i18n.language || 'en';
  const [kind, setKind] = useState<FormatKind>('number');
  const [value, setValue] = useState('1234567.891');
  const [currency, setCurrency] = useState('EUR');
  const [date, setDate] = useState('2026-12-01');
  const [time, setTime] = useState('15:30');
  const [items, setItems] = useState('apples, oranges, pears');

  const kindName = (k: FormatKind): string => {
    switch (k) {
      case 'number':
        return t('lf-number', { defaultValue: 'Number' });
      case 'currency':
        return t('lf-currency', { defaultValue: 'Currency' });
      case 'percent':
        return t('lf-percent', { defaultValue: 'Percentage' });
      case 'compact':
        return t('lf-compact', { defaultValue: 'Compact number' });
      case 'date-long':
        return t('lf-date-long', { defaultValue: 'Date, long' });
      case 'date-short':
        return t('lf-date-short', { defaultValue: 'Date, short' });
      case 'time':
        return t('lf-time', { defaultValue: 'Time' });
      case 'relative':
        return t('lf-relative', { defaultValue: 'Days from today' });
      case 'list':
        return t('lf-list', { defaultValue: 'List' });
      case 'plural':
        return t('lf-plural', { defaultValue: 'Plural category' });
    }
  };

  const instant = useMemo(() => {
    const [y, mo, d] = date.split('-').map(Number);
    const [h, mi] = time.split(':').map(Number);
    return y && mo && d ? Date.UTC(y, mo - 1, d, h ?? 0, mi ?? 0) : Number.NaN;
  }, [date, time]);

  const input = useMemo(
    () => ({ value: Number(value), currency: currency.trim().toUpperCase() || 'USD', instant, items: items.split(',').map((s) => s.trim()).filter(Boolean) }),
    [value, currency, instant, items],
  );
  const showsNumber = !['date-long', 'date-short', 'time', 'list'].includes(kind);
  const showsDate = ['date-long', 'date-short', 'time'].includes(kind);
  const valid = showsNumber ? Number.isFinite(input.value) : showsDate ? Number.isFinite(instant) : input.items.length > 0;

  const rows = useMemo(
    () => (valid ? SHOWCASE_LOCALES.map((locale) => ({ locale, out: formatFor(locale, kind, input), names: localeNames(locale, mine) })) : []),
    [valid, kind, input, mine],
  );

  return (
    <ToolFrame slug="locale">
      <LabeledSelect label={t('lf-kind', { defaultValue: 'Format' })} value={kind} onChange={setKind} options={FORMAT_KINDS.map((k) => ({ value: k, label: kindName(k) }))} />
      {showsNumber && (
        <div className="grid gap-4 sm:grid-cols-2">
          <NumberField label={kind === 'relative' ? t('lf-days', { defaultValue: 'Days (negative for the past)' }) : t('lf-value', { defaultValue: 'Number' })} value={value} onChange={setValue} />
          {kind === 'currency' && <LabeledInput label={t('lf-currency-code', { defaultValue: 'Currency code' })} value={currency} onChange={setCurrency} mono />}
        </div>
      )}
      {showsDate && (
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledInput label={t('lf-date', { defaultValue: 'Date' })} value={date} onChange={setDate} type="date" />
          <LabeledInput label={t('lf-time-field', { defaultValue: 'Time (UTC)' })} value={time} onChange={setTime} type="time" />
        </div>
      )}
      {kind === 'list' && <LabeledInput label={t('lf-items', { defaultValue: 'Items, separated by commas' })} value={items} onChange={setItems} />}
      {rows.length > 0 && (
        <div className="overflow-x-auto">
          <table className="w-full border-collapse text-start text-sm">
            <thead>
              <tr>
                <th scope="col" className="t-label px-2 py-2 text-start">{t('lf-col-locale', { defaultValue: 'Language and region' })}</th>
                <th scope="col" className="t-label px-2 py-2 text-start">{t('lf-col-result', { defaultValue: 'Result' })}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.locale} className="border-b border-site-border align-top">
                  <th scope="row" className="px-2 py-1.5 text-start font-normal">
                    <span className="block">{r.names.translated}</span>
                    <span className="t-meta" dir="ltr">
                      {r.locale}
                    </span>
                  </th>
                  <td className="px-2 py-1.5 font-mono" dir="auto">
                    {r.out ?? t('lf-unsupported', { defaultValue: 'Not supported by this browser' })}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </ToolFrame>
  );
}
