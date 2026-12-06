import * as React from 'react';
import { ChevronDown } from 'lucide-react';
import { cn } from '@/lib/utils';

export interface SelectProps extends Omit<React.SelectHTMLAttributes<HTMLSelectElement>, 'size'> {
  controlSize?: 'sm' | 'default';
  containerClassName?: string;
  placeholder?: string;
}

/**
 * The platform `<select>` on a ruled plate: the browser's own picker, keyboard and form behaviour, with an engraved
 * chevron. Takes `<option>` children and the change event the native control fires, as the site primitive did.
 */
export function Select({
  className,
  containerClassName,
  controlSize = 'default',
  placeholder,
  children,
  ref,
  ...props
}: SelectProps & { ref?: React.Ref<HTMLSelectElement> }) {
  return (
    <span className={cn('lx-select', containerClassName)} data-size={controlSize}>
      <select ref={ref} data-slot="lx-select" className={cn('lx-field lx-select__control', className)} {...props}>
        {placeholder ? (
          <option value="" disabled>
            {placeholder}
          </option>
        ) : null}
        {children}
      </select>
      <ChevronDown className="lx-select__chevron" aria-hidden />
    </span>
  );
}
