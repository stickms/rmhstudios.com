import { memo, useId } from 'react';
import { useTranslation } from 'react-i18next';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';
import { fieldInput, isValidDate } from '@/lib/toolbox/metadata/fields';
import { GENRES } from '@/lib/toolbox/metadata/genres';
import { parsePlace } from '@/lib/toolbox/metadata/geo';
import type { Family, FieldId } from '@/lib/toolbox/metadata/types';
import { fieldChoices, fieldLabel, fieldProblem } from './copy';

/** One field, for one file or for several at once. `mixed` files keep their own values until something is typed. */
export const FieldControl = memo(function FieldControl({
  field,
  family,
  value,
  mixed = false,
  edited = false,
  required = false,
  onChange,
}: {
  field: FieldId;
  family: Family;
  value: string;
  mixed?: boolean;
  /** Differs from what the file says now. */
  edited?: boolean;
  required?: boolean;
  onChange: (field: FieldId, value: string) => void;
}) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const kind = fieldInput(field);
  const choices = fieldChoices(t, field);
  const placeholder = mixed ? t('md-mixed', { defaultValue: 'Different on each' }) : undefined;
  const problem =
    value && kind === 'date' && !isValidDate(value) ? 'date' : value && kind === 'place' && !parsePlace(value) ? 'place' : required && !value && !mixed ? 'required' : null;
  const shared = {
    value,
    placeholder,
    'aria-invalid': problem ? (true as const) : undefined,
    'aria-describedby': problem ? `${id}-problem` : undefined,
  };

  let control;
  if (choices) {
    const known = !value || choices.some((c) => c.value === value);
    control = (
      <Select id={id} value={value} onChange={(e) => onChange(field, e.target.value)}>
        <option value="">{mixed ? placeholder : t('md-not-set', { defaultValue: 'Not set' })}</option>
        {!known && <option value={value}>{value}</option>}
        {choices.map((c) => (
          <option key={c.value} value={c.value}>
            {c.label}
          </option>
        ))}
      </Select>
    );
  } else if (kind === 'long') {
    control = <Textarea id={id} {...shared} autosize className="min-h-20" onChange={(e) => onChange(field, e.target.value)} />;
  } else {
    control = (
      <Input
        id={id}
        {...shared}
        dir={kind === 'number' || kind === 'date' || kind === 'place' ? 'ltr' : 'auto'}
        inputMode={kind === 'number' ? 'numeric' : undefined}
        autoComplete="off"
        spellCheck={false}
        list={kind === 'genre' ? `${id}-genres` : undefined}
        onChange={(e) => onChange(field, e.target.value)}
      />
    );
  }

  return (
    <div className={cn('flex min-w-0 flex-col gap-2', kind === 'long' && 'col-span-full')}>
      <span className="flex items-baseline justify-between gap-2">
        <Label htmlFor={id} className="truncate">
          {fieldLabel(t, field, family)}
        </Label>
        {edited && <span className="t-meta shrink-0">{t('md-edited', { defaultValue: 'Edited' })}</span>}
      </span>
      {control}
      {kind === 'genre' && (
        <datalist id={`${id}-genres`}>
          {GENRES.map((g) => (
            <option key={g} value={g} />
          ))}
        </datalist>
      )}
      {problem && (
        <p id={`${id}-problem`} className="t-meta text-site-danger">
          {fieldProblem(t, problem)}
        </p>
      )}
    </div>
  );
});
