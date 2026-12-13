/**
 * The lab's controls, drawn by lab.css in the microsite's scheme (the Compute page's sliders, the Method page's
 * segmented pill, the blue pill and its outline twin). The site tier's shared controls take the `--site-*` tokens,
 * which this microsite does not use, so these are hand-rolled with that reason recorded on each.
 */
import { useId } from 'react';
import type { ReactNode } from 'react';

export function Seg<T extends string>({
  legend,
  value,
  options,
  onChange,
  hideLegend,
}: {
  legend: string;
  value: T;
  options: readonly { value: T; label: string }[];
  onChange: (v: T) => void;
  hideLegend?: boolean;
}) {
  const name = useId();
  return (
    <fieldset className="lb-seg-field">
      <legend className={hideLegend ? 'lb-sr' : 'lb-label'}>{legend}</legend>
      <div className="lb-seg">
        {options.map((o) => (
          <label key={o.value} className="lb-seg-opt">
            {/* ui-handrolled-ok: a radio in the lab's segmented pill, drawn by lab.css in the microsite's scheme */}
            <input type="radio" name={name} value={o.value} checked={value === o.value} onChange={() => onChange(o.value)} />
            <span>{o.label}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** A slider with its label and its value. `log` maps the track to a logarithmic scale between min and max (min > 0). */
export function Range({
  label,
  value,
  min,
  max,
  step,
  onChange,
  format,
  log,
  zero,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  format: (v: number) => string;
  log?: boolean;
  /** With `log`: the far start of the track is 0. */
  zero?: boolean;
}) {
  const id = useId();
  const lo = Math.log10(min);
  const hi = Math.log10(max);
  const toTrack = (v: number) => (log ? (v <= 0 && zero ? lo - 0.25 : Math.log10(Math.max(min, v))) : v);
  const fromTrack = (x: number) => {
    if (!log) return x;
    if (zero && x < lo) return 0;
    const v = 10 ** x;
    const p = v >= 100 ? 1 : v >= 10 ? 0.1 : v >= 1 ? 0.01 : 0.001;
    return Math.round(v / p) * p;
  };
  return (
    <div className="lb-range">
      <label htmlFor={id} className="lb-range-l">
        {label}
      </label>
      <output htmlFor={id} className="lb-range-v">
        {format(value)}
      </output>
      {/* ui-handrolled-ok: a slider on the lab's stage, styled like the Compute page's (the shared Slider takes the site tokens) */}
      <input
        id={id}
        className="lb-range-in"
        type="range"
        min={log ? (zero ? lo - 0.25 : lo) : min}
        max={log ? hi : max}
        step={log ? 0.01 : (step ?? 1)}
        value={toTrack(value)}
        aria-valuetext={format(value)}
        onChange={(e) => onChange(fromTrack(Number(e.target.value)))}
      />
    </div>
  );
}

export function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="lb-toggle">
      {/* ui-handrolled-ok: a switch on the lab's stage; its state is the word beside it and the knob's side, not colour */}
      <input type="checkbox" role="switch" checked={checked} aria-checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span className="lb-toggle-track" aria-hidden="true" />
      <span>{label}</span>
    </label>
  );
}

export function Pick<T extends string>({
  label,
  value,
  options,
  onChange,
  hideLabel,
}: {
  label: string;
  value: T;
  options: readonly { value: T; label: string }[];
  onChange: (v: T) => void;
  hideLabel?: boolean;
}) {
  const id = useId();
  return (
    <div className="lb-pick">
      <label htmlFor={id} className={hideLabel ? 'lb-sr' : 'lb-label'}>
        {label}
      </label>
      {/* ui-handrolled-ok: a native select on the lab's stage, in the microsite's scheme */}
      <select id={id} className="lb-select" value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </div>
  );
}

export function Text({ label, value, onChange, maxLength }: { label: string; value: string; onChange: (v: string) => void; maxLength: number }) {
  const id = useId();
  return (
    <div className="lb-pick">
      <label htmlFor={id} className="lb-label">
        {label}
      </label>
      {/* ui-handrolled-ok: a text field on the lab's stage, in the microsite's scheme */}
      <input id={id} className="lb-text" type="text" value={value} maxLength={maxLength} onChange={(e) => onChange(e.target.value)} />
    </div>
  );
}

export function Btn({
  children,
  onClick,
  ghost,
  pressed,
  disabled,
  label,
  className = '',
}: {
  children: ReactNode;
  onClick: () => void;
  ghost?: boolean;
  pressed?: boolean;
  disabled?: boolean;
  /** An accessible name when the visible words are not enough. */
  label?: string;
  className?: string;
}) {
  return (
    // ui-handrolled-ok: the microsite's blue pill and its outline twin (shell.css `.ai-btn`), as every page uses them
    <button
      type="button"
      className={`ai-btn lb-btn ${ghost ? 'ai-btn--ghost' : ''} ${className}`.trim()}
      onClick={onClick}
      aria-pressed={pressed}
      aria-label={label}
      disabled={disabled}
    >
      {children}
    </button>
  );
}

/** A word-only action, underlined: delete, done, copy. */
export function Act({ children, onClick, label }: { children: ReactNode; onClick: () => void; label?: string }) {
  return (
    // ui-handrolled-ok: a text action in the lab's inspector, set as the microsite's underlined link
    <button type="button" className="lb-act" onClick={onClick} aria-label={label}>
      {children}
    </button>
  );
}
