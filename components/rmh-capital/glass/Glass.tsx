/**
 * `<Glass>`: one glass control for a page author. It sets the classes (`rc-glass` plus the variant's modifier) and
 * runs `useGlass` with the variant's preset, so the control is frosted on the server and refracts after hydration
 * where it can.
 *
 *   <Glass as="button" type="button" variant="line" onClick={…}>Read the letter</Glass>
 *   <Glass as="a" href="#terms" variant="chip" aria-pressed={on}>Letters</Glass>
 *
 * Use it for one control, never for a large or repeated card (a ticket, a list item): those stay solid. Keep the
 * label's padding at least the bezel (14px for a 48px pill) so text never sits in the bending rim.
 */
import { useRef } from 'react';
import type { AnchorHTMLAttributes, ButtonHTMLAttributes, HTMLAttributes, ReactNode, Ref } from 'react';
import type { GlassPreset } from './displacement';
import { useGlass } from './useGlass';

/** `clear` is bare glass; the rest add `rc-glass--{variant}`. */
export type GlassVariant = 'clear' | 'solid' | 'line' | 'round' | 'chip' | 'bar';

const DEFAULT_PRESET: Record<GlassVariant, GlassPreset> = {
  clear: 'control',
  solid: 'control',
  line: 'control',
  round: 'control',
  chip: 'chip',
  bar: 'bar-top',
};

interface Common {
  variant?: GlassVariant;
  /** The displacement preset; null keeps the control frosted. Defaults by variant. */
  preset?: GlassPreset | null;
  className?: string;
  children?: ReactNode;
}

export type GlassProps =
  | (Common & { as: 'button' } & Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'className' | 'children'>)
  | (Common & { as: 'a' } & Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'className' | 'children'>)
  | (Common & { as?: 'div' | 'span' } & Omit<HTMLAttributes<HTMLElement>, 'className' | 'children'>);

/** The class list for a variant: `rc-glass` and its modifier. */
export function glassClass(variant: GlassVariant = 'clear', extra = ''): string {
  return `rc-glass${variant === 'clear' ? '' : ` rc-glass--${variant}`}${extra ? ` ${extra}` : ''}`;
}

export function Glass(props: GlassProps) {
  const { as = 'div', variant = 'clear', preset, className = '', children, ...rest } = props;
  const ref = useRef<HTMLElement>(null);
  useGlass(ref, preset === undefined ? DEFAULT_PRESET[variant] : preset);
  const cls = glassClass(variant, className);
  const r = ref as Ref<never>;
  if (as === 'button') {
    const b = rest as ButtonHTMLAttributes<HTMLButtonElement>;
    return (
      <button type="button" {...b} ref={r} className={cls}>
        {children}
      </button>
    );
  }
  if (as === 'a') {
    return (
      <a {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)} ref={r} className={cls}>
        {children}
      </a>
    );
  }
  if (as === 'span') {
    return (
      <span {...(rest as HTMLAttributes<HTMLSpanElement>)} ref={r} className={cls}>
        {children}
      </span>
    );
  }
  return (
    <div {...(rest as HTMLAttributes<HTMLDivElement>)} ref={r} className={cls}>
      {children}
    </div>
  );
}
