import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ToolFrame } from '@/components/toolbox/ToolFrame';
import { DATA_FORMATS, parseData, writeData, type DataFormat } from '@/lib/toolbox/data-convert';

type Side = 'a' | 'b';

/** Two linked boxes: edit either, in its own format, and the other is rewritten in its format. */
export function DataTool() {
  const { t } = useTranslation('toolbox');
  const [formatA, setFormatA] = useState<DataFormat>('yaml');
  const [formatB, setFormatB] = useState<DataFormat>('json');
  const [source, setSource] = useState<Side>('a');
  const [text, setText] = useState('name: RMH Studios\ntools:\n  - json\n  - yaml\n  - toml\nopen: true\n');

  const formatName = (f: DataFormat) => (f === 'json' ? 'JSON' : f === 'yaml' ? 'YAML' : 'TOML');
  const options = DATA_FORMATS.map((f) => ({ value: f, label: formatName(f) }));

  const result = useMemo(() => {
    const from = source === 'a' ? formatA : formatB;
    const to = source === 'a' ? formatB : formatA;
    const parsed = parseData(text, from);
    if (!parsed.ok) return { ok: false as const, message: parsed.message };
    if (text.trim() === '') return { ok: true as const, text: '' };
    const written = writeData(parsed.value, to);
    return written.ok ? { ok: true as const, text: written.text } : { ok: false as const, reason: written.reason };
  }, [source, formatA, formatB, text]);

  const a = source === 'a' ? text : result.ok ? result.text : '';
  const b = source === 'b' ? text : result.ok ? result.text : '';
  const error = !result.ok
    ? 'message' in result
      ? result.message
      : result.reason === 'toml-root'
        ? t('data-toml-root', { defaultValue: 'TOML can only hold a table at the top level, not a list or a single value.' })
        : t('data-unsupported', { defaultValue: 'This data cannot be written in that format.' })
    : null;

  return (
    <ToolFrame slug="data">
      <div className="grid gap-4 sm:grid-cols-2">
        <LabeledSelect label={t('data-format-a', { defaultValue: 'First format' })} value={formatA} onChange={setFormatA} options={options} />
        <LabeledSelect label={t('data-format-b', { defaultValue: 'Second format' })} value={formatB} onChange={setFormatB} options={options} />
      </div>
      <AreaField
        label={formatName(formatA)}
        value={a}
        onChange={(v) => {
          setSource('a');
          setText(v);
        }}
        rows={11}
        invalid={error !== null && source === 'a'}
      />
      {error && source === 'a' && <FieldError>{error}</FieldError>}
      <AreaField
        label={formatName(formatB)}
        value={b}
        onChange={(v) => {
          setSource('b');
          setText(v);
        }}
        rows={11}
        invalid={error !== null && source === 'b'}
      />
      {error && source === 'b' && <FieldError>{error}</FieldError>}
    </ToolFrame>
  );
}
