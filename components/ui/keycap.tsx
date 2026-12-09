/**
 * Keycap: a key on an instrument's keypad (a calculator's digits, operators and functions), with travel.
 *
 * Added 2026-12-09 for RMH Calculator (docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 5.9). A key
 * is a real `<button>`, so Enter and Space press it and it takes the kit's focus ring; what it adds to `Button` is the
 * keypad's material:
 *
 *  - `tone`: `membrane` (flush on the ground with an edge), `digit` (a raised key on a skirt), `op` (an inverse ink
 *    key) or `signal` (the one key a keypad answers to, `=`). Each tone keeps its own legend colour when pressed, so no
 *    pressed key borrows another tone's fill.
 *  - `span`: 2 for a key two cells wide (`0`) when the keypad is laid out by columns.
 *  - `pressed`: draws the key pressed in. For a key the keyboard echoes (a key typed on a physical keyboard presses its
 *    on-screen twin) it is visual only; with `toggle` it is also the key's `aria-pressed` (a `2nd` key).
 *  - At least 44 by 44px on every pointer.
 *
 * Colours come from `--keycap-*` custom properties (keycap.css) whose defaults hold on any site ground: the fill is the
 * surface, the legend the ink, the pressed fill the ink 10% into the surface, and the edge the ink 60% into the ground
 * (3:1 or more against the ground and the surface of Day, Night and every official theme; `--site-border` is 1.25:1). A
 * page with its own scheme sets the properties per tone. The press (fill, skirt and 2px travel) is gated on
 * `prefers-reduced-motion: no-preference` and the Globe motion setting: under Still the pressed fill shows and the key
 * does not move.
 */
import type * as React from 'react';
import { cn, cva } from '@/lib/utils';
import './keycap.css';

const keycapVariants = cva('keycap', {
  variants: {
    tone: {
      membrane: 'keycap--membrane',
      digit: 'keycap--digit',
      op: 'keycap--op',
      signal: 'keycap--signal',
    },
    span: {
      '2': 'keycap--span-2',
    },
  },
  defaultVariants: {
    tone: 'digit',
  },
});

export type KeycapTone = 'membrane' | 'digit' | 'op' | 'signal';

export type KeycapProps = Omit<React.ComponentProps<'button'>, 'aria-pressed'> & {
  tone?: KeycapTone;
  /** Two cells wide in a column layout. */
  span?: 2;
  /** Drawn pressed in: the keystroke echo, or a toggle key that is on. */
  pressed?: boolean;
  /** A key that stays on until pressed again (`2nd`): `pressed` becomes its `aria-pressed`. */
  toggle?: boolean;
};

export function Keycap({ className, tone = 'digit', span, pressed, toggle, type = 'button', ...props }: KeycapProps) {
  return (
    <button
      type={type}
      data-slot="keycap"
      data-tone={tone}
      data-pressed={pressed && !toggle ? '' : undefined}
      aria-pressed={toggle ? Boolean(pressed) : undefined}
      className={cn(keycapVariants({ tone, span: span ? '2' : undefined }), className)}
      {...props}
    />
  );
}
