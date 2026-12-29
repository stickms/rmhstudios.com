import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { Checkbox, Radio } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import type { FormField } from './facts';
import type { Pdf } from './use-pdf';

/** The form on a page, filled in where it is. */
export function Fields({ pdf, fields, scale }: { pdf: Pdf; fields: readonly FormField[]; scale: number }) {
  const { t } = useTranslation('toolbox');
  return fields.map((f) => {
    const value = pdf.edits.fields[f.name] ?? f.value;
    const text = typeof value === 'string' ? value : '';
    const height = f.rect.height * scale;
    const box: CSSProperties = { position: 'absolute', left: f.rect.x * scale, top: f.rect.y * scale, width: f.rect.width * scale, height };
    const label = f.name.split('.').at(-1) || t('pdf-field', { defaultValue: 'Form field' });
    const written: CSSProperties = { ...box, minHeight: 0, padding: `0 ${2 * scale}px`, fontSize: Math.max(6, Math.min(12 * scale, height * 0.7)) };
    const common = { className: 'pdf-field rounded-none', value: text };
    switch (f.kind) {
      case 'check':
        return <Checkbox key={f.id} aria-label={label} checked={value === true} onChange={(e) => pdf.setField(f.name, e.target.checked)} className="pdf-field" style={box} />;
      case 'radio':
        return <Radio key={f.id} aria-label={`${label} ${f.option}`} name={`pdf-${f.name}`} checked={value === f.option} onChange={() => pdf.setField(f.name, f.option)} className="pdf-field" style={box} />;
      case 'choice':
        return (
          <div key={f.id} style={box}>
            <Select aria-label={label} value={text} onChange={(e) => pdf.setField(f.name, e.target.value)} className="pdf-field h-full min-h-0 rounded-none px-1" style={{ fontSize: written.fontSize }}>
              {!f.options.some((o) => o.value === '') && <option value="">{t('pdf-field-none', { defaultValue: 'None' })}</option>}
              {f.options.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </div>
        );
      case 'area':
        return <Textarea key={f.id} aria-label={label} {...common} style={{ ...written, padding: 2 * scale, fontSize: Math.min(11 * scale, 16), lineHeight: 1.2 }} onChange={(e) => pdf.setField(f.name, e.target.value)} />;
      default:
        return <Input key={f.id} aria-label={label} {...common} maxLength={f.maxLength} style={written} onChange={(e) => pdf.setField(f.name, e.target.value)} />;
    }
  });
}
