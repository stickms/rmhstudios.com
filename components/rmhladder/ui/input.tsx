import * as React from 'react';
import { cn } from '@/lib/utils';

export type InputProps = React.InputHTMLAttributes<HTMLInputElement>;

/** A ruled entry line on the plate: paper fill, ink rule, 40px high (44px on touch). */
export function Input({ className, ref, ...props }: InputProps & { ref?: React.Ref<HTMLInputElement> }) {
  return <input data-slot="lx-input" ref={ref} className={cn('lx-field', className)} {...props} />;
}
