import * as React from 'react';
import { cn } from '@/lib/utils';

export type CheckboxProps = Omit<React.ComponentProps<'input'>, 'type'>;

/** The platform checkbox, inked in sanguine (`accent-color`), 16px (20px on touch). */
export function Checkbox({ className, ...props }: CheckboxProps) {
  return <input type="checkbox" data-slot="lx-checkbox" className={cn('lx-check', className)} {...props} />;
}
