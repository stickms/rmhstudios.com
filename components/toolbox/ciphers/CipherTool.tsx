import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField, LabeledInput, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { FieldError, ToolFrame } from '@/components/toolbox/ToolFrame';
import { atbash, caesar, fromMorse, toMorse, toNato, vigenere } from '@/lib/toolbox/ciphers';

type Kind = 'morse' | 'nato' | 'caesar' | 'atbash' | 'vigenere';
type Side = 'plain' | 'coded';

/** Two linked boxes where the code can be read both ways; NATO is write-only. */
export function CipherTool() {
  const { t } = useTranslation('toolbox');
  const [kind, setKind] = useState<Kind>('morse');
  const [source, setSource] = useState<Side>('plain');
  const [text, setText] = useState('SOS HELP');
  const [shift, setShift] = useState('13');
  const [key, setKey] = useState('LEMON');

  const reversible = kind !== 'nato';
  const side: Side = reversible ? source : 'plain';
  const s = Math.floor(Number(shift) || 0);

  const { plain, coded, error } = useMemo(() => {
    const fail = { plain: '', coded: '', error: true };
    if (side === 'plain') {
      switch (kind) {
        case 'morse':
          return { plain: text, coded: toMorse(text), error: false };
        case 'nato':
          return { plain: text, coded: toNato(text), error: false };
        case 'caesar':
          return { plain: text, coded: caesar(text, s), error: false };
        case 'atbash':
          return { plain: text, coded: atbash(text), error: false };
        case 'vigenere': {
          const out = vigenere(text, key);
          return out === null ? { plain: text, coded: '', error: true } : { plain: text, coded: out, error: false };
        }
      }
    }
    switch (kind) {
      case 'morse': {
        const out = fromMorse(text);
        return out === null ? { ...fail, coded: text } : { plain: out, coded: text, error: false };
      }
      case 'caesar':
        return { plain: caesar(text, -s), coded: text, error: false };
      case 'atbash':
        return { plain: atbash(text), coded: text, error: false };
      case 'vigenere': {
        const out = vigenere(text, key, true);
        return out === null ? { ...fail, coded: text } : { plain: out, coded: text, error: false };
      }
      default:
        return fail;
    }
  }, [kind, side, text, s, key]);

  const kindName = (k: Kind): string => {
    switch (k) {
      case 'morse':
        return t('cipher-morse', { defaultValue: 'Morse code' });
      case 'nato':
        return t('cipher-nato', { defaultValue: 'NATO phonetic alphabet' });
      case 'caesar':
        return t('cipher-caesar', { defaultValue: 'Caesar shift (13 is ROT13)' });
      case 'atbash':
        return t('cipher-atbash', { defaultValue: 'Atbash' });
      case 'vigenere':
        return t('cipher-vigenere', { defaultValue: 'Vigenère' });
    }
  };

  return (
    <ToolFrame slug="ciphers">
      <LabeledSelect
        label={t('cipher-kind', { defaultValue: 'Code' })}
        value={kind}
        onChange={(k: Kind) => {
          setKind(k);
          setSource('plain');
        }}
        options={(['morse', 'nato', 'caesar', 'atbash', 'vigenere'] as const).map((k) => ({ value: k, label: kindName(k) }))}
      />
      {kind === 'caesar' && <NumberField label={t('cipher-shift', { defaultValue: 'Shift by' })} value={shift} onChange={setShift} step="1" />}
      {kind === 'vigenere' && <LabeledInput label={t('cipher-key', { defaultValue: 'Key (letters)' })} value={key} onChange={setKey} mono invalid={!/[A-Za-z]/.test(key)} />}
      <AreaField
        label={t('cipher-plain', { defaultValue: 'Plain text' })}
        value={plain}
        onChange={(v) => {
          setSource('plain');
          setText(v);
        }}
        rows={5}
        mono={false}
      />
      <AreaField
        label={t('cipher-coded', { defaultValue: 'Coded' })}
        value={coded}
        onChange={
          reversible
            ? (v) => {
                setSource('coded');
                setText(v);
              }
            : undefined
        }
        readOnly={!reversible}
        rows={5}
        invalid={error}
      />
      {error && (
        <FieldError>
          {kind === 'vigenere' ? t('cipher-key-error', { defaultValue: 'The key needs at least one letter.' }) : t('cipher-morse-error', { defaultValue: 'Some of this is not Morse code. Use dots and dashes, a space between letters and a slash between words.' })}
        </FieldError>
      )}
    </ToolFrame>
  );
}
