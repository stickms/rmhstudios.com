import { useId, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { FieldError, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { ENCODINGS, decode, encode, type Encoding } from '@/lib/toolbox/encode';

type Side = 'plain' | 'encoded';

/**
 * Two linked boxes: type in either and the other follows. `source` records which
 * box was edited last; the other is always derived from it, so there is no
 * direction to switch and no "use as input" step.
 */
export function EncodeTool() {
  const { t } = useTranslation('toolbox');
  const plainId = useId();
  const encodedId = useId();
  const encodingId = useId();
  const [encoding, setEncoding] = useState<Encoding>('base64');
  const [source, setSource] = useState<Side>('plain');
  const [text, setText] = useState('');

  const encodingName = (e: Encoding): string => {
    switch (e) {
      case 'base64':
        return t('encode-base64', { defaultValue: 'Base64' });
      case 'base64url':
        return t('encode-base64url', { defaultValue: 'Base64, URL-safe' });
      case 'url':
        return t('encode-url', { defaultValue: 'URL (percent-encoding)' });
      case 'html':
        return t('encode-html', { defaultValue: 'HTML entities' });
      case 'hex':
        return t('encode-hex', { defaultValue: 'Hexadecimal bytes' });
    }
  };

  const derived = useMemo(
    () => (source === 'plain' ? ({ ok: true, text: encode(text, encoding) } as const) : decode(text, encoding)),
    [source, text, encoding],
  );

  const plain = source === 'plain' ? text : derived.ok ? derived.text : '';
  const encoded = source === 'encoded' ? text : derived.ok ? derived.text : '';
  const error = !derived.ok ? derived : null;

  const edit = (side: Side, value: string) => {
    setSource(side);
    setText(value);
  };

  const errorText = (side: Side) => {
    if (!error || error.ok || source !== side) return null;
    return error.reason === 'invalid-utf8'
      ? t('encode-invalid-utf8', { defaultValue: 'This decodes to bytes that are not UTF-8 text.' })
      : t('encode-invalid-input', {
          defaultValue: 'This is not valid {{encoding}}.',
          encoding: encodingName(encoding),
        });
  };

  const box = (side: Side, id: string, label: string, value: string) => (
    <ToolSection title={label} action={<CopyButton value={value} disabled={!value} />}>
      <Label htmlFor={id} className="sr-only">
        {label}
      </Label>
      <Textarea
        id={id}
        value={value}
        onChange={(e) => edit(side, e.target.value)}
        rows={6}
        spellCheck={false}
        dir="ltr"
        className="font-mono"
        aria-invalid={errorText(side) ? true : undefined}
      />
      {errorText(side) && <FieldError>{errorText(side)}</FieldError>}
    </ToolSection>
  );

  return (
    <ToolFrame slug="encode">
      <div className="flex flex-col gap-2">
        <Label htmlFor={encodingId}>{t('encode-encoding', { defaultValue: 'Encoding' })}</Label>
        <Select id={encodingId} value={encoding} onChange={(e) => setEncoding(e.target.value as Encoding)}>
          {ENCODINGS.map((e) => (
            <option key={e} value={e}>
              {encodingName(e)}
            </option>
          ))}
        </Select>
      </div>
      {box('plain', plainId, t('encode-input-plain', { defaultValue: 'Plain text' }), plain)}
      {box('encoded', encodedId, t('encode-input-encoded', { defaultValue: 'Encoded text' }), encoded)}
    </ToolFrame>
  );
}
