import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { AreaField, LabeledInput, LabeledSelect } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { NORMAL_FORMS, charFromCode, inspectCodePoints, normalizeText, textSizes, type Category, type NormalForm } from '@/lib/toolbox/unicode';

export function UnicodeTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [text, setText] = useState('Café 😀 ½ — é');
  const [code, setCode] = useState('');
  const [form, setForm] = useState<NormalForm>('NFC');
  const sizes = useMemo(() => textSizes(text), [text]);
  const { items, truncated, total } = useMemo(() => inspectCodePoints(text), [text]);
  const fromCode = charFromCode(code);
  const normalized = normalizeText(text, form);
  const num = (n: number) => new Intl.NumberFormat(locale).format(n);

  const category = (c: Category): string => {
    switch (c) {
      case 'letter':
        return t('uni-letter', { defaultValue: 'Letter' });
      case 'mark':
        return t('uni-mark', { defaultValue: 'Combining mark' });
      case 'number':
        return t('uni-number', { defaultValue: 'Number' });
      case 'punctuation':
        return t('uni-punctuation', { defaultValue: 'Punctuation' });
      case 'symbol':
        return t('uni-symbol', { defaultValue: 'Symbol' });
      case 'separator':
        return t('uni-separator', { defaultValue: 'Space' });
      case 'control':
        return t('uni-control', { defaultValue: 'Control' });
      case 'other':
        return t('uni-other', { defaultValue: 'Other' });
    }
  };

  return (
    <ToolFrame slug="unicode">
      <AreaField label={t('uni-input', { defaultValue: 'Text' })} value={text} onChange={setText} rows={4} mono={false} />
      <ToolSection title={t('uni-sizes', { defaultValue: 'Size' })}>
        <div>
          <ResultRow label={t('uni-graphemes', { defaultValue: 'Characters as you see them' })} value={num(sizes.graphemes)} />
          <ResultRow label={t('uni-codepoints', { defaultValue: 'Code points' })} value={num(sizes.codePoints)} />
          <ResultRow label={t('uni-utf8', { defaultValue: 'UTF-8 bytes' })} value={num(sizes.utf8Bytes)} />
          <ResultRow label={t('uni-utf16', { defaultValue: 'UTF-16 units' })} value={num(sizes.utf16Units)} />
        </div>
      </ToolSection>
      {items.length > 0 && (
        <ToolSection title={t('uni-points', { defaultValue: 'Each character' })}>
          <div className="overflow-x-auto">
            <table className="w-full border-collapse text-start text-sm">
              <thead>
                <tr>
                  <th scope="col" className="t-label px-2 py-2 text-start">{t('uni-col-char', { defaultValue: 'Character' })}</th>
                  <th scope="col" className="t-label px-2 py-2 text-start">{t('uni-col-code', { defaultValue: 'Code point' })}</th>
                  <th scope="col" className="t-label px-2 py-2 text-start">UTF-8</th>
                  <th scope="col" className="t-label px-2 py-2 text-start">UTF-16</th>
                  <th scope="col" className="t-label px-2 py-2 text-start">HTML</th>
                  <th scope="col" className="t-label px-2 py-2 text-start">{t('uni-col-kind', { defaultValue: 'Kind' })}</th>
                </tr>
              </thead>
              <tbody>
                {items.map((c, i) => (
                  <tr key={i} className="border-b border-site-border font-mono">
                    <td className="px-2 py-1.5 text-lg">{c.category === 'control' || c.category === 'separator' ? '␣' : c.char}</td>
                    <td className="px-2 py-1.5" dir="ltr">{c.hex}</td>
                    <td className="px-2 py-1.5" dir="ltr">{c.utf8}</td>
                    <td className="px-2 py-1.5" dir="ltr">{c.utf16}</td>
                    <td className="px-2 py-1.5" dir="ltr">{c.entity}</td>
                    <td className="px-2 py-1.5 font-sans">{category(c.category)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {truncated && <p className="t-meta">{t('uni-truncated', { defaultValue: 'Showing the first {{shown}} of {{total}} characters.', shown: items.length, total })}</p>}
        </ToolSection>
      )}
      <ToolSection title={t('uni-lookup', { defaultValue: 'Find a character by code' })}>
        <LabeledInput label={t('uni-code', { defaultValue: 'Code point' })} value={code} onChange={setCode} mono placeholder="U+1F600, 0x41, &#233;" invalid={code.trim() !== '' && !fromCode} />
        {fromCode && <ResultRow label={t('uni-found', { defaultValue: 'Character' })} value={fromCode} action={<CopyButton value={fromCode} />} />}
      </ToolSection>
      <ToolSection title={t('uni-normalize', { defaultValue: 'Normalise' })}>
        <LabeledSelect label={t('uni-form', { defaultValue: 'Form' })} value={form} onChange={setForm} options={NORMAL_FORMS.map((f) => ({ value: f, label: f }))} />
        <AreaField label={t('uni-normalized', { defaultValue: 'Result' })} value={normalized} readOnly rows={3} mono={false} />
      </ToolSection>
    </ToolFrame>
  );
}
