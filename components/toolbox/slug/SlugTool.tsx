import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { AreaField, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { ToolFrame, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { slugify, titleCase, type TitleStyle } from '@/lib/toolbox/slug';

type Mode = 'slug' | 'title';

export function SlugTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('slug');
  const [text, setText] = useState('The Quick Brown Fox: Jumps Over the Lazy Dog');
  const [separator, setSeparator] = useState<'-' | '_' | '.'>('-');
  const [lowercase, setLowercase] = useState(true);
  const [max, setMax] = useState('0');
  const [style, setStyle] = useState<TitleStyle>('ap');

  const lines = text.split('\n');
  const output =
    mode === 'slug'
      ? lines.map((line) => slugify(line, { separator, lowercase, maxLength: Math.max(0, Math.floor(Number(max) || 0)) })).join('\n')
      : lines.map((line) => titleCase(line, style)).join('\n');

  return (
    <ToolFrame slug="slug">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('slug-mode', { defaultValue: 'What to make' })}
        tabs={[
          { id: 'slug', label: t('slug-tab-slug', { defaultValue: 'URL slug' }) },
          { id: 'title', label: t('slug-tab-title', { defaultValue: 'Title case' }) },
        ]}
      />
      <AreaField label={t('slug-input', { defaultValue: 'Text, one per line' })} value={text} onChange={setText} rows={5} mono={false} />
      {mode === 'slug' ? (
        <div className="grid gap-4 sm:grid-cols-2">
          <LabeledSelect
            label={t('slug-separator', { defaultValue: 'Separator' })}
            value={separator}
            onChange={setSeparator}
            options={[
              { value: '-', label: t('slug-hyphen', { defaultValue: 'Hyphen (-)' }) },
              { value: '_', label: t('slug-underscore', { defaultValue: 'Underscore (_)' }) },
              { value: '.', label: t('slug-dot', { defaultValue: 'Dot (.)' }) },
            ]}
          />
          <NumberField label={t('slug-max', { defaultValue: 'Longest allowed (0 for no limit)' })} value={max} onChange={setMax} min={0} step="1" />
          <ToolSwitch label={t('slug-lower', { defaultValue: 'Lowercase' })} checked={lowercase} onCheckedChange={setLowercase} />
        </div>
      ) : (
        <LabeledSelect
          label={t('title-style', { defaultValue: 'Style' })}
          value={style}
          onChange={setStyle}
          options={[
            { value: 'ap', label: t('title-ap', { defaultValue: 'Headline (small words stay lower)' }) },
            { value: 'all', label: t('title-all', { defaultValue: 'Capitalise every word' }) },
            { value: 'sentence', label: t('title-sentence', { defaultValue: 'Sentence case' }) },
          ]}
        />
      )}
      <AreaField label={t('slug-output', { defaultValue: 'Result' })} value={output} readOnly rows={5} mono={mode === 'slug'} />
    </ToolFrame>
  );
}
