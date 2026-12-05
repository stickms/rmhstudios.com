import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ToolFrame } from '@/components/toolbox/ToolFrame';
import { ESCAPE_KINDS, escapeText, unescapeText, type EscapeKind } from '@/lib/toolbox/escape';

type Side = 'plain' | 'escaped';

/** Two linked boxes: the text as you mean it, and as it must be written inside quotes. */
export function EscapeTool() {
  const { t } = useTranslation('toolbox');
  const [kind, setKind] = useState<EscapeKind>('json');
  const [source, setSource] = useState<Side>('plain');
  const [text, setText] = useState('He said "hi"\nand left a\\path.');

  const kindName = (k: EscapeKind): string => {
    switch (k) {
      case 'json':
        return t('escape-json', { defaultValue: 'JSON string' });
      case 'javascript':
        return t('escape-javascript', { defaultValue: 'JavaScript string' });
      case 'regex':
        return t('escape-regex', { defaultValue: 'Regular expression' });
      case 'sql':
        return t('escape-sql', { defaultValue: 'SQL string' });
      case 'shell':
        return t('escape-shell', { defaultValue: 'Shell (single quotes)' });
      case 'csv':
        return t('escape-csv', { defaultValue: 'CSV field' });
      case 'xml':
        return t('escape-xml', { defaultValue: 'XML and HTML' });
    }
  };

  const derived = useMemo(() => (source === 'plain' ? ({ ok: true, text: escapeText(text, kind) } as const) : unescapeText(text, kind)), [source, text, kind]);
  const plain = source === 'plain' ? text : derived.ok ? derived.text : '';
  const escaped = source === 'escaped' ? text : derived.ok ? derived.text : '';

  return (
    <ToolFrame slug="escape">
      <LabeledSelect label={t('escape-kind', { defaultValue: 'Escape for' })} value={kind} onChange={setKind} options={ESCAPE_KINDS.map((k) => ({ value: k, label: kindName(k) }))} />
      <AreaField
        label={t('escape-plain', { defaultValue: 'Plain text' })}
        value={plain}
        onChange={(v) => {
          setSource('plain');
          setText(v);
        }}
        rows={6}
      />
      <AreaField
        label={t('escape-escaped', { defaultValue: 'Escaped' })}
        value={escaped}
        onChange={(v) => {
          setSource('escaped');
          setText(v);
        }}
        rows={6}
        invalid={!derived.ok}
      />
      {!derived.ok && <FieldError>{t('escape-error', { defaultValue: 'This is not valid {{kind}} escaping.', kind: kindName(kind) })}</FieldError>}
    </ToolFrame>
  );
}
