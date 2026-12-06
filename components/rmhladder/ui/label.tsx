import * as React from 'react';
import { cn } from '@/lib/utils';

/** A field caption. The caller supplies `htmlFor` or wraps the control. */
export function Label({ className, onMouseDown, ...props }: React.ComponentProps<'label'>) {
  return (
    // eslint-disable-next-line jsx-a11y/label-has-associated-control -- a primitive: the caller links the control
    <label
      data-slot="lx-label"
      className={cn('lx-label', className)}
      onMouseDown={(event) => {
        onMouseDown?.(event);
        if (!event.defaultPrevented && event.detail > 1) event.preventDefault();
      }}
      {...props}
    />
  );
}
