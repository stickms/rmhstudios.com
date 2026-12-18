/**
 * What paper has for controls (paper.css, CONTROLS): underlined words, check boxes, ruled lines to write on, a stamp.
 * Every one is a 44px target by padding, takes the focus ring, and is never told by colour alone. No icon, no pill, no
 * fill. Words go through `t()` in `c-rmh-research`.
 *
 * `Act` is a router link, an `a` or a `button` by its props. The router form takes its route as a string with
 * `params`, `search` and `hash`; the router checks it when it builds the address.
 */
import { useEffect, useId, useRef, useState, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { orFallback } from '@/lib/errors/settle';

const NS = 'c-rmh-research';

const cx = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(' ');

/** Where an act goes: a route of the site, a plain address, or a function. */
export type ActTarget =
  | { to: string; params?: Record<string, string>; search?: object; hash?: string; replace?: boolean; resetScroll?: boolean }
  | { href: string; external?: boolean }
  | { onClick: () => void; type?: 'button' | 'submit' };

interface ActStyle {
  /** Weight 600 and a 2px underline at rest. One per placard. */
  primary?: boolean;
  tone?: 'stamp';
  className?: string;
  'aria-label'?: string;
  'aria-current'?: 'page' | 'true' | boolean;
  'aria-expanded'?: boolean;
  'aria-controls'?: string;
  disabled?: boolean;
  id?: string;
  children: ReactNode;
}
export type ActProps = ActStyle & ActTarget;

/** A word or two, underlined. A route is a `Link`, an address an `a`, a function a `button`. */
export function Act(props: ActProps) {
  const { primary, tone, className, children, disabled, ...rest } = props;
  const cls = cx('pp-act', className);
  const common = {
    className: cls,
    'data-primary': primary ? '' : undefined,
    'data-tone': tone,
    id: props.id,
    'aria-label': props['aria-label'],
    'aria-current': props['aria-current'],
    'aria-expanded': props['aria-expanded'],
    'aria-controls': props['aria-controls'],
  };
  if ('to' in rest) {
    // The route is checked by the router when the address is built.
    return (
      <Link
        {...common}
        to={rest.to as never}
        params={rest.params as never}
        search={rest.search as never}
        hash={rest.hash}
        replace={rest.replace}
        resetScroll={rest.resetScroll}
      >
        {children}
      </Link>
    );
  }
  if ('href' in rest) {
    return (
      <a {...common} href={rest.href} {...(rest.external ? { target: '_blank', rel: 'noopener noreferrer' } : {})}>
        {children}
      </a>
    );
  }
  return (
    <button {...common} type={rest.type ?? 'button'} onClick={rest.onClick} disabled={disabled} aria-disabled={disabled || undefined}>
      {children}
    </button>
  );
}

/** Acts in a row, 28px apart, wrapping; the primary first. One per placard. */
export function ActLine({ children, className, label }: { children: ReactNode; className?: string; label?: string }) {
  return (
    <div className={cx('pp-actline', className)} role={label ? 'group' : undefined} aria-label={label}>
      {children}
    </div>
  );
}

// ── Check ────────────────────────────────────────────────────────────────

export interface CheckProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'children' | 'className'> {
  label: ReactNode;
  /** A count in the typed hand at the row's end. */
  count?: ReactNode;
  className?: string;
}

/** A real checkbox under a 16px square. Checked: two strokes corner to corner, and the label in weight 600. */
export function Check({ label, count, className, ...input }: CheckProps) {
  return (
    <label className={cx('pp-check', className)}>
      <input {...input} type="checkbox" className="pp-check-input" />
      <span className="pp-check-box" aria-hidden="true" />
      <span className="pp-check-text">{label}</span>
      {count != null ? <span className="pp-check-count">{count}</span> : null}
    </label>
  );
}

// ── Choice ───────────────────────────────────────────────────────────────

export interface ChoiceOption<V extends string> {
  value: V;
  label: ReactNode;
  count?: ReactNode;
  /** Present when the choice is an address (sort, index, view, status): drawn as a link with `aria-current`. */
  link?: Extract<ActTarget, { to: string }> | { href: string };
  disabled?: boolean;
}

export interface ChoiceProps<V extends string> {
  /** What is being chosen, in the typed hand above the words. Always a name for the group. */
  label: string;
  /** Hide the label visually (the group keeps its name). */
  hideLabel?: boolean;
  value: V;
  options: readonly ChoiceOption<V>[];
  onChange?: (value: V) => void;
  name?: string;
  layout?: 'row' | 'column';
  className?: string;
}

/** A radio group as words in a row or a column. The chosen one has a 6px ink square before it and weight 600. */
export function Choice<V extends string>({ label, hideLabel, value, options, onChange, name, layout = 'row', className }: ChoiceProps<V>) {
  const auto = useId();
  const group = name ?? auto;
  const links = options.some((o) => o.link);
  const body = options.map((o) => {
    const chosen = o.value === value;
    const inner = (
      <>
        <span className="pp-choice-mark" aria-hidden="true" />
        <span className="pp-choice-text">{o.label}</span>
        {o.count != null ? <span className="pp-choice-count">{o.count}</span> : null}
      </>
    );
    if (o.link) {
      const cur = chosen ? ('true' as const) : undefined;
      return 'to' in o.link ? (
        <Link
          key={o.value}
          className="pp-choice-item"
          data-chosen={chosen ? '' : undefined}
          activeOptions={{ exact: true, includeSearch: true }}
          aria-current={cur}
          to={o.link.to as never}
          params={o.link.params as never}
          search={o.link.search as never}
          hash={o.link.hash}
          replace={o.link.replace}
          resetScroll={o.link.resetScroll}
        >
          {inner}
        </Link>
      ) : (
        <a key={o.value} className="pp-choice-item" data-chosen={chosen ? '' : undefined} aria-current={cur} href={o.link.href}>
          {inner}
        </a>
      );
    }
    return (
      <label key={o.value} className="pp-choice-item">
        <input type="radio" name={group} value={o.value} checked={chosen} disabled={o.disabled} onChange={() => onChange?.(o.value)} />
        {inner}
      </label>
    );
  });
  const legend = <span className={cx('pp-choice-legend', hideLabel && 'pp-vh')}>{label}</span>;
  if (links) {
    return (
      <nav className={cx('pp-choice', className)} data-layout={layout} aria-label={label}>
        {legend}
        <div className="pp-choice-items">{body}</div>
      </nav>
    );
  }
  return (
    <fieldset className={cx('pp-choice', className)} data-layout={layout}>
      <legend className={cx('pp-choice-legend', hideLabel && 'pp-vh')}>{label}</legend>
      <div className="pp-choice-items" role="radiogroup" aria-label={label}>
        {body}
      </div>
    </fieldset>
  );
}

// ── Field and Pick ───────────────────────────────────────────────────────

type FieldBase = {
  label: string;
  hideLabel?: boolean;
  hint?: ReactNode;
  error?: string;
  className?: string;
  /** `title`: the sheet's one search field, set at the title's size. `short`: a number's width. */
  look?: 'title' | 'short';
};
export type FieldProps =
  | (FieldBase & { multiline?: false } & Omit<InputHTMLAttributes<HTMLInputElement>, 'className' | 'children'>)
  | (FieldBase & { multiline: true } & Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'className' | 'children'>);

/** A label in the typed hand above a ruled line: no box. 16px (so iOS does not zoom) and 44px tall. */
export function Field(props: FieldProps) {
  const auto = useId();
  const { label, hideLabel, hint, error, className, look, multiline, ...rest } = props;
  const id = (rest as { id?: string }).id ?? auto;
  const hintId = hint || error ? `${id}-hint` : undefined;
  const shared = {
    id,
    className: 'pp-field-input',
    'aria-invalid': error ? true : undefined,
    'aria-describedby': hintId,
  };
  return (
    <div className={cx('pp-field', look && `pp-field--${look}`, className)}>
      <label className={cx('pp-field-label', hideLabel && 'pp-vh')} htmlFor={id}>
        {label}
      </label>
      {multiline ? (
        <textarea {...(rest as TextareaHTMLAttributes<HTMLTextAreaElement>)} {...shared} id={id} />
      ) : (
        <input type="text" {...(rest as InputHTMLAttributes<HTMLInputElement>)} {...shared} id={id} />
      )}
      {hintId ? (
        <p id={hintId} className="pp-field-hint" role={error ? 'alert' : undefined}>
          {error ?? hint}
        </p>
      ) : null}
    </div>
  );
}

export interface PickProps extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'className' | 'children'> {
  label: string;
  hideLabel?: boolean;
  className?: string;
  children: ReactNode;
}

/** A native select set as a Field, with a small ink chevron drawn in CSS. Only where a list is too long for a Choice. */
export function Pick({ label, hideLabel, className, children, ...select }: PickProps) {
  const auto = useId();
  const id = select.id ?? auto;
  return (
    <div className={cx('pp-pick', className)}>
      <label className={cx('pp-field-label', hideLabel && 'pp-vh')} htmlFor={id}>
        {label}
      </label>
      <select {...select} id={id} className="pp-pick-select">
        {children}
      </select>
    </div>
  );
}

// ── Stamp, Copy, Notice ──────────────────────────────────────────────────

/** A word in a frame, turned two degrees (not under Still, not in forced colours). `alert` is the one red. */
export function Stamp({ tone = 'note', children }: { tone?: 'alert' | 'note'; children: ReactNode }) {
  return (
    <span className="pp-stamp" data-tone={tone}>
      {children}
    </span>
  );
}

/** An act whose word turns to "Copied" for two seconds. `what` names it for a screen reader ("Copy DOI"). */
export function Copy({ text, what }: { text: string; what?: string }) {
  const { t } = useTranslation(NS);
  const [done, setDone] = useState(false);
  const [failed, setFailed] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    [],
  );
  const settle = (ok: boolean) => {
    setDone(ok);
    setFailed(!ok);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      setDone(false);
      setFailed(false);
    }, ok ? 2000 : 6000);
  };
  const copy = () => {
    const board = typeof navigator === 'undefined' ? undefined : navigator.clipboard;
    if (!board) return settle(false);
    void orFallback(board.writeText(text).then(() => true), false, { source: 'rmh-research:copy' }).then(settle);
  };
  const word = t('pp-copy', { defaultValue: 'Copy' });
  return (
    <span className="pp-copy">
      <button type="button" className="pp-act" onClick={copy} aria-label={what ? t('pp-copy-what', { defaultValue: 'Copy {{what}}', what }) : undefined}>
        {done ? t('pp-copied', { defaultValue: 'Copied' }) : word}
      </button>
      <span className={failed ? 'pp-copy-fail' : 'pp-vh'} role="status" aria-live="polite">
        {done ? t('pp-copied', { defaultValue: 'Copied' }) : failed ? t('pp-copy-failed', { defaultValue: 'Not copied. Select the text.' }) : ''}
      </span>
    </span>
  );
}

/** A block in the text column with a 2px rule at its inline start, a stamp and one or two sentences. */
export function Notice({ stamp, tone = 'ink', children, className }: { stamp?: ReactNode; tone?: 'ink' | 'stamp'; children?: ReactNode; className?: string }) {
  return (
    <div className={cx('pp-notice', className)} data-tone={tone} role="note">
      {stamp ? (
        <div className="pp-notice-stamp">
          <Stamp tone={tone === 'stamp' ? 'alert' : 'note'}>{stamp}</Stamp>
        </div>
      ) : null}
      {children}
    </div>
  );
}

// ── Confirm ──────────────────────────────────────────────────────────────

export interface ConfirmProps {
  title: string;
  body?: ReactNode;
  /** The act's own word ("Remove"), in the stamp's red. */
  confirm: string;
  cancel?: string;
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * The only dialog: a small sheet of the same paper centred over a dimmed room, for a destructive act. Mount it while it
 * is open. Focus starts on Cancel, Escape cancels, and focus returns to what had it. It is the one fixed layer on a
 * sheet, so room.css hides it unless the sheet is held.
 */
export function Confirm({ title, body, confirm, cancel, onConfirm, onCancel }: ConfirmProps) {
  const { t } = useTranslation(NS);
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLElement>('[data-cancel]')?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onCancel();
      } else if (e.key === 'Tab') {
        // two acts and nothing else: keep the focus between them
        const acts = ref.current?.querySelectorAll<HTMLElement>('button');
        if (!acts?.length) return;
        const first = acts[0]!;
        const last = acts[acts.length - 1]!;
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      prev?.focus?.();
    };
  }, [onCancel]);
  return (
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions -- the scrim: a pointer shortcut for Cancel; the keyboard has Escape and the Cancel act
    <div className="pp-confirm" onMouseDown={(e) => e.target === e.currentTarget && onCancel()}>
      <div ref={ref} className="pp-confirm-sheet" role="alertdialog" aria-modal="true" aria-labelledby={titleId}>
        <p id={titleId} className="pp-confirm-title">
          {title}
        </p>
        {body ? <div className="pp-confirm-body">{body}</div> : null}
        <div className="pp-confirm-acts">
          <button type="button" className="pp-act" data-cancel="" onClick={onCancel}>
            {cancel ?? t('pp-cancel', { defaultValue: 'Cancel' })}
          </button>
          <button type="button" className="pp-act" data-tone="stamp" data-primary="" onClick={onConfirm}>
            {confirm}
          </button>
        </div>
      </div>
    </div>
  );
}
