/**
 * ChoiceGroup: a value chosen from two to five options, sent with a request (a radio group of Buttons).
 *
 * It is not a `<Tabs>`: tabs switch views, this sets a value (an angle mode, a model), so it is the WAI-ARIA radio
 * pattern, which `components/ui/__tests__/group-conversions.test.tsx` already sanctions as Buttons in a labelled group.
 *
 *  - One `role="radiogroup"` with one tab stop: the chosen option. Arrow keys move and choose (Left and Right swap in a
 *    right-to-left page), Home and End choose the first and the last.
 *  - Options are equal width on a track with an edge. The chosen option sits on a thumb that slides between them
 *    (`--choice-index`, negated in RTL), weight 600, with a check glyph before its word, so the choice is never shown
 *    by colour alone (design.md section 1).
 *  - 44px tall under a coarse pointer; 32px on a fine one, with a 44px hit area on `::before`.
 *  - `description` (a hint) is wired by `aria-describedby`; `descriptionClassName` can hide it visually (`sr-only`).
 *    It takes its own direction (`dir="auto"`), so an untranslated sentence keeps its full stop at its end.
 *  - An option's `name` names its radio when the painted label is an abbreviation or set in capitals.
 *  - Colours are `--choice-*` custom properties (choice-group.css) whose defaults hold 3:1 on any site ground; a page
 *    with its own scheme sets them (RMH Calculator: bench, edge, ink and the ground as the thumb's ink).
 *
 * The thumb's slide is gated on `prefers-reduced-motion: no-preference` and the Globe motion setting, so under Still
 * the thumb jumps.
 */
import { useId, useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { Check } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import './choice-group.css';

export interface ChoiceOption<T extends string> {
  value: T;
  /** Already translated. */
  label: ReactNode;
  /**
   * The option's accessible name, already translated, when the painted label is not the words to read: an
   * abbreviation ("RAD" is named "Radians"), or a label a page sets in capitals, which some screen readers spell out.
   */
  name?: string;
}

export interface ChoiceGroupProps<T extends string> {
  value: T;
  onChange: (value: T) => void;
  options: readonly ChoiceOption<T>[];
  /** Accessible name of the group (already translated). */
  'aria-label': string;
  /** A sentence about the current choice, joined to the group by `aria-describedby`. */
  description?: ReactNode;
  descriptionClassName?: string;
  disabled?: boolean;
  className?: string;
}

/**
 * Where a key press moves the choice: the index to choose, or null when the key is not the group's. Pure, so the
 * keyboard contract is tested without a DOM (components/ui/__tests__/choice-group.test.tsx).
 */
export function choiceKeyTarget(key: string, index: number, count: number, rtl = false): number | null {
  if (count <= 0) return null;
  const next = (index + 1) % count;
  const prev = (index - 1 + count) % count;
  switch (key) {
    case 'ArrowDown':
      return next;
    case 'ArrowUp':
      return prev;
    case 'ArrowRight':
      return rtl ? prev : next;
    case 'ArrowLeft':
      return rtl ? next : prev;
    case 'Home':
      return 0;
    case 'End':
      return count - 1;
    default:
      return null;
  }
}

export function ChoiceGroup<T extends string>({
  value,
  onChange,
  options,
  'aria-label': ariaLabel,
  description,
  descriptionClassName,
  disabled,
  className,
}: ChoiceGroupProps<T>) {
  const descId = useId();
  const groupRef = useRef<HTMLDivElement>(null);
  const index = Math.max(
    0,
    options.findIndex((o) => o.value === value),
  );

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const rtl = groupRef.current ? getComputedStyle(groupRef.current).direction === 'rtl' : false;
    const target = choiceKeyTarget(e.key, index, options.length, rtl);
    if (target === null) return;
    e.preventDefault();
    const option = options[target];
    if (!option) return;
    if (option.value !== value) onChange(option.value);
    groupRef.current?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[target]?.focus();
  };

  return (
    <div data-slot="choice-field" className={className}>
      <div
        ref={groupRef}
        data-slot="choice-group"
        role="radiogroup"
        aria-label={ariaLabel}
        aria-describedby={description ? descId : undefined}
        aria-disabled={disabled || undefined}
        onKeyDown={onKeyDown}
        style={
          {
            '--choice-index': index,
            '--choice-count': options.length,
          } as CSSProperties
        }
      >
        <span data-slot="choice-thumb" aria-hidden />
        {options.map((option) => {
          const checked = option.value === value;
          return (
            <Button
              key={option.value}
              type="button"
              role="radio"
              aria-checked={checked}
              aria-label={option.name}
              tabIndex={checked ? 0 : -1}
              disabled={disabled}
              data-affordance="none"
              onClick={() => {
                if (!checked) onChange(option.value);
              }}
            >
              <Check data-slot="choice-check" aria-hidden />
              <span>{option.label}</span>
            </Button>
          );
        })}
      </div>
      {description ? (
        <p id={descId} data-slot="choice-description" dir="auto" className={cn(descriptionClassName)}>
          {description}
        </p>
      ) : null}
    </div>
  );
}
