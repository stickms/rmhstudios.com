import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { LabeledSelect, LabeledInput } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { HARMONIES, harmony, hslString, oklchString, parseAnyColor, rgbString, shades, toHex, type Harmony } from '@/lib/toolbox/color-tools';

function Swatch({ hex, label }: { hex: string; label: string }) {
  return (
    <li className="flex min-w-0 flex-col gap-1">
      <span aria-hidden className="h-12 w-full rounded-site border border-site-border" style={{ backgroundColor: hex }} />
      <span className="t-meta" dir="ltr">
        {label}
      </span>
      <span className="font-mono text-xs" dir="ltr">
        {hex}
      </span>
    </li>
  );
}

export function ColorTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState('#2563eb');
  const [kind, setKind] = useState<Harmony>('triadic');
  const rgb = parseAnyColor(text);
  const hex = rgb ? toHex(rgb) : '#000000';

  const harmonyName = (h: Harmony): string => {
    switch (h) {
      case 'complementary':
        return t('color-harmony-complementary', { defaultValue: 'Complementary' });
      case 'analogous':
        return t('color-harmony-analogous', { defaultValue: 'Analogous' });
      case 'triadic':
        return t('color-harmony-triadic', { defaultValue: 'Triadic' });
      case 'tetradic':
        return t('color-harmony-tetradic', { defaultValue: 'Tetradic' });
      case 'split':
        return t('color-harmony-split', { defaultValue: 'Split complementary' });
    }
  };

  return (
    <ToolFrame slug="color">
      <div className="grid gap-4 sm:grid-cols-[1fr_6rem]">
        <LabeledInput label={t('color-input', { defaultValue: 'Colour' })} value={text} onChange={setText} mono placeholder="#2563eb, rgb(37 99 235), hsl(221, 83%, 53%), oklch(55% 0.2 262)" invalid={text.trim() !== '' && !rgb} />
        <LabeledInput
          label={t('color-pick', { defaultValue: 'Pick' })}
          value={hex}
          onChange={setText}
          type="color"
        />
      </div>
      {!rgb && <FieldError>{t('color-error', { defaultValue: 'Use a hex colour, rgb(), hsl() or oklch().' })}</FieldError>}
      {rgb && (
        <>
          <ToolSection title={t('color-formats', { defaultValue: 'Formats' })}>
            <div>
              {[hex, rgbString(rgb), hslString(rgb), oklchString(rgb)].map((value, i) => (
                <ResultRow key={i} label={['HEX', 'RGB', 'HSL', 'OKLCH'][i] as string} value={value} action={<CopyButton value={value} />} />
              ))}
            </div>
          </ToolSection>
          <ToolSection title={t('color-shades', { defaultValue: 'Shades' })}>
            <ul className="grid grid-cols-3 gap-3 sm:grid-cols-6">
              {shades(rgb).map((s) => (
                <Swatch key={s.step} hex={toHex(s.rgb)} label={String(s.step)} />
              ))}
            </ul>
          </ToolSection>
          <ToolSection title={t('color-harmony', { defaultValue: 'Matching colours' })}>
            <LabeledSelect
              label={t('color-harmony-kind', { defaultValue: 'Scheme' })}
              value={kind}
              onChange={setKind}
              options={HARMONIES.map((h) => ({ value: h, label: harmonyName(h) }))}
            />
            <ul className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              {harmony(rgb, kind).map((c, i) => (
                <Swatch key={i} hex={toHex(c)} label={harmonyName(kind)} />
              ))}
            </ul>
          </ToolSection>
        </>
      )}
    </ToolFrame>
  );
}
