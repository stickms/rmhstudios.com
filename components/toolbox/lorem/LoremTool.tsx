import { useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Tabs } from '@/components/ui/tabs';
import { AreaField, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { ToolFrame, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { writeCsv } from '@/lib/toolbox/csv';
import { FAKE_FIELDS, fakeRecords, lorem, type FakeField, type LoremUnit } from '@/lib/toolbox/lorem';

type Mode = 'text' | 'data';
type Format = 'json' | 'csv';

export function LoremTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('text');
  // Each press of Generate bumps this, so the same inputs make fresh text.
  const [round, setRound] = useState(0);
  const [unit, setUnit] = useState<LoremUnit>('paragraphs');
  const [count, setCount] = useState('3');
  const [classic, setClassic] = useState(true);
  const [fields, setFields] = useState<Set<FakeField>>(() => new Set<FakeField>(['id', 'fullName', 'email', 'city', 'date']));
  const [rows, setRows] = useState('10');
  const [format, setFormat] = useState<Format>('json');

  // Generated in the handler, not on render, so the server's markup and the browser's agree.
  const [output, setOutput] = useState('');
  const generate = () => {
    setRound((r) => r + 1);
    if (mode === 'text') {
      setOutput(lorem(unit, Number(count) || 1, classic));
    } else {
      const chosen = FAKE_FIELDS.filter((f) => fields.has(f));
      const records = fakeRecords(Number(rows) || 1, chosen);
      setOutput(format === 'json' ? JSON.stringify(records, null, 2) : writeCsv([chosen as string[], ...records.map((r) => chosen.map((f) => String(r[f])))], ',', '\n'));
    }
  };

  const fieldName = (f: FakeField): string => {
    switch (f) {
      case 'id':
        return t('fake-id', { defaultValue: 'ID (UUID)' });
      case 'firstName':
        return t('fake-first', { defaultValue: 'First name' });
      case 'lastName':
        return t('fake-last', { defaultValue: 'Last name' });
      case 'fullName':
        return t('fake-full', { defaultValue: 'Full name' });
      case 'email':
        return t('fake-email', { defaultValue: 'Email' });
      case 'phone':
        return t('fake-phone', { defaultValue: 'Phone' });
      case 'company':
        return t('fake-company', { defaultValue: 'Company' });
      case 'address':
        return t('fake-address', { defaultValue: 'Street address' });
      case 'city':
        return t('fake-city', { defaultValue: 'City' });
      case 'country':
        return t('fake-country', { defaultValue: 'Country' });
      case 'date':
        return t('fake-date', { defaultValue: 'Date' });
      case 'number':
        return t('fake-number', { defaultValue: 'Number' });
      case 'boolean':
        return t('fake-boolean', { defaultValue: 'True or false' });
    }
  };

  return (
    <ToolFrame slug="lorem">
      <Tabs
        value={mode}
        onChange={(id) => {
          setMode(id as Mode);
          setOutput('');
        }}
        aria-label={t('lorem-mode', { defaultValue: 'What to generate' })}
        tabs={[
          { id: 'text', label: t('lorem-tab-text', { defaultValue: 'Placeholder text' }) },
          { id: 'data', label: t('lorem-tab-data', { defaultValue: 'Fake data' }) },
        ]}
      />
      {mode === 'text' ? (
        <>
          <div className="grid gap-4 sm:grid-cols-2">
            <NumberField label={t('lorem-count', { defaultValue: 'How many' })} value={count} onChange={setCount} min={1} max={500} step="1" />
            <LabeledSelect
              label={t('lorem-unit', { defaultValue: 'Of' })}
              value={unit}
              onChange={setUnit}
              options={[
                { value: 'paragraphs', label: t('lorem-paragraphs', { defaultValue: 'Paragraphs' }) },
                { value: 'sentences', label: t('lorem-sentences', { defaultValue: 'Sentences' }) },
                { value: 'words', label: t('lorem-words', { defaultValue: 'Words' }) },
              ]}
            />
          </div>
          <ToolSwitch label={t('lorem-classic', { defaultValue: 'Start with “Lorem ipsum dolor sit amet”' })} checked={classic} onCheckedChange={setClassic} />
        </>
      ) : (
        <>
          <div className="grid gap-4 sm:grid-cols-2">
            <NumberField label={t('fake-rows', { defaultValue: 'Rows' })} value={rows} onChange={setRows} min={1} max={1000} step="1" />
            <LabeledSelect
              label={t('fake-format', { defaultValue: 'Format' })}
              value={format}
              onChange={setFormat}
              options={[
                { value: 'json', label: 'JSON' },
                { value: 'csv', label: 'CSV' },
              ]}
            />
          </div>
          <fieldset className="grid gap-x-6 sm:grid-cols-2">
            <legend className="t-label pb-1">{t('fake-fields', { defaultValue: 'Fields' })}</legend>
            {FAKE_FIELDS.map((f) => (
              <ToolSwitch
                key={f}
                label={fieldName(f)}
                checked={fields.has(f)}
                onCheckedChange={(on) =>
                  setFields((prev) => {
                    const next = new Set(prev);
                    if (on) next.add(f);
                    else next.delete(f);
                    return next;
                  })
                }
              />
            ))}
          </fieldset>
        </>
      )}
      <div>
        <Button variant="primary" onClick={generate} disabled={mode === 'data' && fields.size === 0}>
          <RefreshCw aria-hidden />
          {round === 0 ? t('lorem-generate', { defaultValue: 'Generate' }) : t('lorem-again', { defaultValue: 'Generate again' })}
        </Button>
      </div>
      {output && <AreaField label={t('lorem-output', { defaultValue: 'Result' })} value={output} readOnly rows={12} mono={mode === 'data'} />}
    </ToolFrame>
  );
}
