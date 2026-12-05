import * as React from 'react';

import { cn } from '@/lib/utils';

/**
 * The site's checkbox and radio: the platform control (so keyboard, form submission and screen readers are exactly the
 * browser's), sized once and drawn in the accent through the global `accent-color` (base-interaction.css). Callers pass
 * `checked`/`onChange` as they would to an `<input>`; there is no `type` prop because the component is the type.
 *
 * Put the label around it (or point a `<label htmlFor>` at its `id`) so the label is the larger hit area; on touch the
 * box itself grows to 20px.
 */
const BASE = 'size-4 shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5';

export type CheckboxProps = Omit<React.ComponentProps<'input'>, 'type'>;

export function Checkbox({ className, ...props }: CheckboxProps) {
  return <input type="checkbox" data-slot="checkbox" className={cn(BASE, 'rounded-site-sm', className)} {...props} />;
}

export function Radio({ className, ...props }: CheckboxProps) {
  return <input type="radio" data-slot="radio" className={cn(BASE, className)} {...props} />;
}
