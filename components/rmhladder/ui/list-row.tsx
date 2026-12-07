import * as React from 'react';
import { cn } from '@/lib/utils';

/** A row that is one control (an alert to open): the row is the 44px hit area and fills on hover. */
export function ListRow({
  className,
  type = 'button',
  selected,
  ...props
}: React.ComponentProps<'button'> & { selected?: boolean }) {
  return (
    <button
      type={type}
      data-slot="lx-list-row"
      aria-current={selected ? 'true' : undefined}
      className={cn('lx-listrow', selected && 'is-selected', className)}
      {...props}
    />
  );
}
