import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { keywordDensity } from '@/lib/toolbox/keywords';

type Size = '1' | '2' | '3';

export function KeywordsTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [text, setText] = useState('');
  const [size, setSize] = useState<Size>('1');
  const [stop, setStop] = useState(true);
  const [minLength, setMinLength] = useState('3');
  const [top, setTop] = useState('20');
  const result = useMemo(
    () => keywordDensity(text, { size: Number(size) as 1 | 2 | 3, ignoreStopWords: stop, minLength: Math.max(1, Number(minLength) || 1), top: Math.max(1, Math.min(200, Number(top) || 20)) }),
    [text, size, stop, minLength, top],
  );
  const pct = (n: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(n);

  return (
    <ToolFrame slug="keywords">
      <AreaField label={t('kw-input', { defaultValue: 'Text' })} value={text} onChange={setText} rows={9} mono={false} placeholder={t('kw-placeholder', { defaultValue: 'Paste an article or page copy' })} />
      <div className="grid gap-4 sm:grid-cols-3">
        <LabeledSelect
          label={t('kw-size', { defaultValue: 'Count' })}
          value={size}
          onChange={setSize}
          options={[
            { value: '1', label: t('kw-words', { defaultValue: 'Single words' }) },
            { value: '2', label: t('kw-pairs', { defaultValue: 'Two-word phrases' }) },
            { value: '3', label: t('kw-triples', { defaultValue: 'Three-word phrases' }) },
          ]}
        />
        <NumberField label={t('kw-min', { defaultValue: 'Shortest word' })} value={minLength} onChange={setMinLength} min={1} step="1" />
        <NumberField label={t('kw-top', { defaultValue: 'Show the top' })} value={top} onChange={setTop} min={1} max={200} step="1" />
      </div>
      <ToolSwitch label={t('kw-stop', { defaultValue: 'Ignore common words (the, and, of...)' })} checked={stop} onCheckedChange={setStop} />
      {result.totalWords > 0 && (
        <ToolSection title={t('kw-result', { defaultValue_one: '{{count}} word, {{unique}} different', defaultValue: '{{count}} words, {{unique}} different', count: result.totalWords, unique: result.unique })}>
          <div>
            {result.rows.map((row) => (
              <ResultRow key={row.phrase} label={row.phrase} mono={false} value={`${row.count} · ${pct(row.density)}%`} />
            ))}
          </div>
        </ToolSection>
      )}
    </ToolFrame>
  );
}
