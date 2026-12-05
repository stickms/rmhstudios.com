import * as React from 'react';

import { cn, cva } from '@/lib/utils';

const labelVariants = cva(
  'text-sm font-medium leading-snug tracking-[-0.01em] text-site-text peer-disabled:cursor-not-allowed peer-disabled:opacity-70',
);

const Label = ({ className, onMouseDown, ...props }: React.ComponentProps<'label'>) => (
  // A primitive: the caller supplies `htmlFor` or the wrapped control, as with the Radix label this replaced.
  // eslint-disable-next-line jsx-a11y/label-has-associated-control
  <label
    data-slot="label"
    className={cn(labelVariants(), className)}
    onMouseDown={(event) => {
      onMouseDown?.(event);
      // A double click on a label would select its text; the click should only focus the control it names.
      if (!event.defaultPrevented && event.detail > 1) event.preventDefault();
    }}
    {...props}
  />
);

export { Label };
