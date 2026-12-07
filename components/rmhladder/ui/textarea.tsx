import * as React from 'react';
import { cn } from '@/lib/utils';

export interface TextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  /** Grow with the content (`field-sizing: content`) up to 40vh. */
  autosize?: boolean;
}

/** A multi-line entry on the plate. Member text takes its direction from its first strong character. */
export function Textarea({
  className,
  autosize = false,
  ref,
  ...props
}: TextareaProps & { ref?: React.Ref<HTMLTextAreaElement> }) {
  return (
    <textarea
      data-slot="lx-textarea"
      dir="auto"
      ref={ref}
      className={cn('lx-field lx-field--area', autosize && 'lx-field--autosize', className)}
      {...props}
    />
  );
}
