import * as React from 'react';

import { cn } from '@/lib/utils';

/**
 * A row that is one control: a person to pick, a playlist to add to, a poll option, a notification. The row is the hit
 * area (44px high on touch), it reads as its text, and hover fills it with `--site-bg-subtle` in 90 ms (M1), the same
 * grammar as a `MenuItem` without the menu role. Rows sit on the page's 1px rules (R3), so there is no box of its own.
 *
 * Use it instead of a hand-written full-width `<button>`; a row inside a floating menu is a `MenuItem`. Layout extras
 * (a column, a trailing control) come through `className`, but its colour, hover and spacing are this component's.
 */
export function ListRow({
  className,
  type = 'button',
  selected,
  ...props
}: React.ComponentProps<'button'> & {
  /** The row is the current choice (a picker's selected option): marked for assistive tech, drawn in ink. */
  selected?: boolean;
}) {
  return (
    <button
      type={type}
      data-slot="list-row"
      aria-current={selected ? 'true' : undefined}
      className={cn(
        'flex min-h-11 w-full items-center gap-3 py-2 text-start text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50',
        selected && 'font-semibold',
        className,
      )}
      {...props}
    />
  );
}
