import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField, LabeledInput, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { DEFAULT_CLEAN, cleanText, type CleanOptions, type SortMode } from '@/lib/toolbox/text-clean';

export function CleanTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState('  banana\n\napple  \nApple\nbanana\n\n\ncherry');
  const [o, setO] = useState<CleanOptions>(DEFAULT_CLEAN);
  const set = <K extends keyof CleanOptions>(key: K, value: CleanOptions[K]) => setO((prev) => ({ ...prev, [key]: value }));
  const result = useMemo(() => cleanText(text, o), [text, o]);

  return (
    <ToolFrame slug="clean">
      <AreaField label={t('clean-input', { defaultValue: 'Text' })} value={text} onChange={setText} rows={8} />
      <ToolSection title={t('clean-lines', { defaultValue: 'Lines' })}>
        <div className="grid gap-x-6 sm:grid-cols-2">
          <ToolSwitch label={t('clean-trim', { defaultValue: 'Trim each line' })} checked={o.trimLines} onCheckedChange={(v) => set('trimLines', v)} />
          <ToolSwitch label={t('clean-collapse-spaces', { defaultValue: 'Collapse repeated spaces' })} checked={o.collapseSpaces} onCheckedChange={(v) => set('collapseSpaces', v)} />
          <ToolSwitch label={t('clean-remove-blank', { defaultValue: 'Remove blank lines' })} checked={o.removeBlank} onCheckedChange={(v) => set('removeBlank', v)} />
          <ToolSwitch label={t('clean-collapse-blank', { defaultValue: 'Squeeze blank runs into one' })} checked={o.collapseBlank} onCheckedChange={(v) => set('collapseBlank', v)} />
          <ToolSwitch label={t('clean-dedupe', { defaultValue: 'Remove duplicate lines' })} checked={o.dedupe} onCheckedChange={(v) => set('dedupe', v)} />
          <ToolSwitch label={t('clean-dedupe-case', { defaultValue: 'Ignore case when comparing' })} checked={o.dedupeIgnoreCase} onCheckedChange={(v) => set('dedupeIgnoreCase', v)} />
          <ToolSwitch label={t('clean-number', { defaultValue: 'Number the lines' })} checked={o.numberLines} onCheckedChange={(v) => set('numberLines', v)} />
        </div>
        <LabeledSelect
          label={t('clean-sort', { defaultValue: 'Sort' })}
          value={o.sort}
          onChange={(v: SortMode) => set('sort', v)}
          options={[
            { value: 'none', label: t('clean-sort-none', { defaultValue: 'Keep the order' }) },
            { value: 'az', label: t('clean-sort-az', { defaultValue: 'A to Z' }) },
            { value: 'za', label: t('clean-sort-za', { defaultValue: 'Z to A' }) },
            { value: 'natural', label: t('clean-sort-natural', { defaultValue: 'By number' }) },
            { value: 'length', label: t('clean-sort-length', { defaultValue: 'By length' }) },
            { value: 'reverse', label: t('clean-sort-reverse', { defaultValue: 'Reverse' }) },
          ]}
        />
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledInput label={t('clean-prefix', { defaultValue: 'Add to the start of each line' })} value={o.prefix} onChange={(v) => set('prefix', v)} mono />
          <LabeledInput label={t('clean-suffix', { defaultValue: 'Add to the end of each line' })} value={o.suffix} onChange={(v) => set('suffix', v)} mono />
        </div>
      </ToolSection>
      <ToolSection title={t('clean-replace', { defaultValue: 'Find and replace' })}>
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledInput label={t('clean-find', { defaultValue: 'Find' })} value={o.find} onChange={(v) => set('find', v)} mono invalid={!result.ok} />
          <LabeledInput label={t('clean-replace-with', { defaultValue: 'Replace with' })} value={o.replace} onChange={(v) => set('replace', v)} mono />
        </div>
        <div className="grid gap-x-6 sm:grid-cols-2">
          <ToolSwitch label={t('clean-regex', { defaultValue: 'Find is a regular expression' })} checked={o.findIsRegex} onCheckedChange={(v) => set('findIsRegex', v)} />
          <ToolSwitch label={t('clean-ignore-case', { defaultValue: 'Ignore case' })} checked={o.findIgnoreCase} onCheckedChange={(v) => set('findIgnoreCase', v)} />
        </div>
        {!result.ok && <FieldError>{t('clean-regex-error', { defaultValue: 'That is not a valid regular expression.' })}</FieldError>}
      </ToolSection>
      {result.ok && (
        <>
          <AreaField label={t('clean-output', { defaultValue: 'Result' })} value={result.text} readOnly rows={8} />
          <p className="t-meta" aria-live="polite">
            {t('clean-summary', { defaultValue_one: '{{count}} line, {{removed}} removed', defaultValue: '{{count}} lines, {{removed}} removed', count: result.lines, removed: result.removed })}
          </p>
        </>
      )}
    </ToolFrame>
  );
}
