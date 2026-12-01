import { useDeferredValue, useId, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { FieldError, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { detectDelimiter, jsonToRows, parseCsv, rowsToJson, writeCsv } from '@/lib/toolbox/csv';

type Side = 'csv' | 'json';
type DelimiterChoice = 'auto' | ',' | ';' | 'tab' | '|';

/** Rows the preview table draws; the converted text always holds every row. */
const PREVIEW_ROWS = 20;

/**
 * Two linked boxes, CSV and JSON: edit either and the other follows. `source`
 * is the box edited last; the other is derived from it.
 */
export function CsvTool() {
  const { t } = useTranslation('toolbox');
  const csvId = useId();
  const jsonId = useId();
  const delimiterId = useId();
  const [source, setSource] = useState<Side>('csv');
  const [text, setText] = useState('');
  const [delimiterChoice, setDelimiterChoice] = useState<DelimiterChoice>('auto');
  const [header, setHeader] = useState(true);
  const [infer, setInfer] = useState(true);
  const input = useDeferredValue(text);

  const delimiter =
    delimiterChoice === 'auto'
      ? source === 'csv'
        ? detectDelimiter(input)
        : ','
      : delimiterChoice === 'tab'
        ? '\t'
        : delimiterChoice;

  const result = useMemo(() => {
    if (input.trim() === '') return null;
    if (source === 'csv') {
      const parsed = parseCsv(input, delimiter);
      return {
        csv: input,
        json: JSON.stringify(rowsToJson(parsed.rows, { header, infer }), null, 2),
        rows: parsed.rows,
        warning: parsed.unterminatedQuoteAt
          ? t('csv-unterminated', {
              defaultValue: 'A quoted field opened on line {{line}} never closes.',
              line: parsed.unterminatedQuoteAt.line,
            })
          : null,
        error: null,
      };
    }
    const rows = jsonToRows(input);
    if (!rows.ok) {
      return {
        csv: '',
        json: input,
        rows: [],
        warning: null,
        error:
          rows.reason === 'invalid-json'
            ? t('csv-invalid-json', { defaultValue: 'This is not valid JSON.' })
            : t('csv-not-array', { defaultValue: 'The JSON must be an array of objects or of arrays.' }),
      };
    }
    return { csv: writeCsv(rows.rows, delimiter), json: input, rows: rows.rows, warning: null, error: null };
  }, [input, source, delimiter, header, infer, t]);

  const edit = (side: Side, value: string) => {
    setSource(side);
    setText(value);
  };

  // While typing, show the raw text in the box being edited, not its deferred copy.
  const csvValue = source === 'csv' ? text : (result?.csv ?? '');
  const jsonValue = source === 'json' ? text : (result?.json ?? '');
  const hasHeader = source === 'json' || header;

  const delimiterName = (d: string) =>
    d === '\t'
      ? t('csv-delimiter-tab', { defaultValue: 'Tab' })
      : d === ';'
        ? t('csv-delimiter-semicolon', { defaultValue: 'Semicolon' })
        : d === '|'
          ? t('csv-delimiter-pipe', { defaultValue: 'Pipe' })
          : t('csv-delimiter-comma', { defaultValue: 'Comma' });

  const [head, ...body] = result?.rows ?? [];

  const pane = (side: Side, id: string, label: string, value: string, error: string | null) => (
    <ToolSection title={label} action={<CopyButton value={value} disabled={!value} />}>
      <Label htmlFor={id} className="sr-only">
        {label}
      </Label>
      <Textarea
        id={id}
        value={value}
        onChange={(e) => edit(side, e.target.value)}
        rows={10}
        spellCheck={false}
        dir="ltr"
        className="font-mono"
        aria-invalid={error ? true : undefined}
      />
      {error && <FieldError>{error}</FieldError>}
    </ToolSection>
  );

  return (
    <ToolFrame slug="csv">
      {pane(
        'csv',
        csvId,
        t('csv-input-csv', { defaultValue: 'CSV' }),
        csvValue,
        source === 'csv' ? (result?.warning ?? null) : null,
      )}
      {pane(
        'json',
        jsonId,
        t('csv-input-json', { defaultValue: 'JSON array' }),
        jsonValue,
        source === 'json' ? (result?.error ?? null) : null,
      )}
      <div className="flex flex-wrap items-end gap-x-6 gap-y-3">
        <div className="flex flex-col gap-2">
          <Label htmlFor={delimiterId}>{t('csv-delimiter', { defaultValue: 'Delimiter' })}</Label>
          <Select
            id={delimiterId}
            value={delimiterChoice}
            onChange={(e) => setDelimiterChoice(e.target.value as DelimiterChoice)}
          >
            <option value="auto">
              {source === 'csv' && input.trim()
                ? t('csv-delimiter-auto-found', { defaultValue: 'Detect ({{found}})', found: delimiterName(delimiter) })
                : t('csv-delimiter-auto', { defaultValue: 'Detect' })}
            </option>
            <option value=",">{delimiterName(',')}</option>
            <option value=";">{delimiterName(';')}</option>
            <option value="tab">{delimiterName('\t')}</option>
            <option value="|">{delimiterName('|')}</option>
          </Select>
        </div>
        {source === 'csv' && (
          <>
            <ToolSwitch
              label={t('csv-header', { defaultValue: 'First row is a header' })}
              checked={header}
              onCheckedChange={setHeader}
            />
            <ToolSwitch
              label={t('csv-infer', { defaultValue: 'Read numbers and true/false' })}
              checked={infer}
              onCheckedChange={setInfer}
            />
          </>
        )}
      </div>

      {result && !result.error && (
        <>
          {head && (
            <ToolSection
              title={t('csv-preview', {
                defaultValue: 'Preview, {{rows}} rows',
                rows: hasHeader ? body.length : result.rows.length,
              })}
            >
              <div className="overflow-x-auto">
                <table className="w-full border-collapse text-left text-sm">
                  {hasHeader && (
                    <thead>
                      <tr>
                        {head.map((cell, i) => (
                          <th key={i} scope="col" className="t-label border-b border-site-border px-2 py-2">
                            {cell}
                          </th>
                        ))}
                      </tr>
                    </thead>
                  )}
                  <tbody>
                    {(hasHeader ? body : result.rows)
                      .slice(0, PREVIEW_ROWS)
                      .map((row, r) => (
                        <tr key={r} className="border-b border-site-border">
                          {row.map((cell, c) => (
                            <td key={c} className="max-w-60 truncate px-2 py-2 font-mono">
                              {cell}
                            </td>
                          ))}
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
            </ToolSection>
          )}
        </>
      )}
    </ToolFrame>
  );
}
