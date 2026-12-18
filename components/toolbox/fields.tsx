import { useId, type ReactNode } from 'react';
import { CopyButton } from '@/components/ui/copy-button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';

/** A labelled number field. `value` stays a string so a half-typed "1." is not rewritten under the cursor. */
export function NumberField({
  label,
  value,
  onChange,
  min,
  max,
  step = 'any',
  invalid,
  hint,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  min?: number;
  max?: number;
  step?: string;
  invalid?: boolean;
  hint?: string;
  /** Shown while the field is empty, such as what an empty field means ("No limit"). */
  placeholder?: string;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        type="number"
        inputMode="decimal"
        min={min}
        max={max}
        step={step}
        placeholder={placeholder}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        dir="ltr"
        aria-invalid={invalid ? true : undefined}
      />
      {hint && <p className="t-meta">{hint}</p>}
    </div>
  );
}

/** A labelled single-line text field. */
export function LabeledInput({
  label,
  value,
  onChange,
  mono = false,
  placeholder,
  invalid,
  type = 'text',
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  mono?: boolean;
  placeholder?: string;
  invalid?: boolean;
  type?: 'text' | 'date' | 'time' | 'datetime-local' | 'color';
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        type={type}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        spellCheck={false}
        autoComplete="off"
        dir="ltr"
        className={mono ? 'font-mono' : undefined}
        placeholder={placeholder}
        aria-invalid={invalid ? true : undefined}
      />
    </div>
  );
}

/** A labelled select over `{ value, label }` options. */
export function LabeledSelect<T extends string>({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: T;
  onChange: (value: T) => void;
  options: readonly { value: T; label: string }[];
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Select id={id} value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </Select>
    </div>
  );
}

/** A labelled multi-line field. */
export function AreaField({
  label,
  value,
  onChange,
  rows = 8,
  mono = true,
  placeholder,
  invalid,
  readOnly,
  action,
}: {
  label: string;
  value: string;
  onChange?: (value: string) => void;
  rows?: number;
  mono?: boolean;
  placeholder?: string;
  invalid?: boolean;
  readOnly?: boolean;
  /** Extra controls beside the label, after the copy button. */
  action?: ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-3">
        <Label htmlFor={id}>{label}</Label>
        <span className="flex items-center gap-1">
          {action}
          <CopyButton value={value} disabled={!value} />
        </span>
      </div>
      <Textarea
        id={id}
        value={value}
        onChange={onChange ? (e) => onChange(e.target.value) : undefined}
        readOnly={readOnly}
        rows={rows}
        spellCheck={false}
        dir="ltr"
        className={mono ? 'font-mono' : undefined}
        placeholder={placeholder}
        aria-invalid={invalid ? true : undefined}
      />
    </div>
  );
}
