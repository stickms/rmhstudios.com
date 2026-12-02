import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { AreaField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { evaluateLines, formatResult, type CalcError } from '@/lib/toolbox/calc';

const SAMPLE = '# Monthly budget\nrent = 1200\nfood = 450\ntransport = 90\ntotal = rent + food + transport\ntotal * 12\n15% of total\nsqrt(144) + 2 ^ 3';

export function CalcTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [text, setText] = useState(SAMPLE);
  const lines = useMemo(() => text.split(/\r?\n/), [text]);
  const results = useMemo(() => evaluateLines(text), [text]);

  const errorText = (error: CalcError, detail?: string): string => {
    switch (error) {
      case 'syntax':
        return t('calc-error-syntax', { defaultValue: 'Could not read this line' });
      case 'unknown-name':
        return t('calc-error-name', { defaultValue: '“{{name}}” is not defined', name: detail ?? '' });
      case 'divide-by-zero':
        return t('calc-error-zero', { defaultValue: 'Cannot divide by zero' });
      case 'bad-argument':
        return t('calc-error-args', { defaultValue: 'Wrong number of values for {{name}}', name: detail ?? '' });
      case 'not-finite':
        return t('calc-error-finite', { defaultValue: 'Not a real number' });
    }
  };

  return (
    <ToolFrame slug="calc">
      <AreaField label={t('calc-input', { defaultValue: 'One calculation per line' })} value={text} onChange={setText} rows={9} />
      <ToolSection title={t('calc-results', { defaultValue: 'Results' })}>
        <ul>
          {results.map((r, i) => {
            if (r.kind === 'blank') return null;
            const line = (lines[i] ?? '').trim();
            if (r.kind === 'comment') {
              return (
                <li key={i} className="rule-row py-2">
                  <span className="t-label">{r.text}</span>
                </li>
              );
            }
            if (r.kind === 'error') {
              return (
                <li key={i} className="rule-row flex flex-col gap-1 py-2" role="alert">
                  <code dir="ltr" className="break-all font-mono text-sm">
                    {line}
                  </code>
                  <span className="t-body text-site-danger">{errorText(r.error, r.detail)}</span>
                </li>
              );
            }
            const shown = formatResult(r.value, locale);
            return (
              <li key={i}>
                <ResultRow label={<code dir="ltr" className="font-mono text-sm break-all">{line}</code>} value={shown} action={<CopyButton value={String(Number(r.value.toPrecision(12)))} />} />
              </li>
            );
          })}
        </ul>
      </ToolSection>
      <p className="t-meta">
        {t('calc-help', {
          defaultValue: 'Name a value with x = 5. Use ans for the line above, 20% of 150 for percentages, and functions like sqrt, round, min, max, sin, log. Lines starting with # are notes.',
        })}
      </p>
    </ToolFrame>
  );
}
