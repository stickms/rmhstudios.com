import * as React from 'react';
import { Check, TriangleAlert, X } from 'lucide-react';
import { cn } from '@/lib/utils';

type BadgeVariant = 'default' | 'solid' | 'success' | 'warning' | 'danger';

/** Status tags carry a glyph as well as a colour, so the meaning survives colour-vision loss (WCAG 1.4.1). */
const STATUS_ICONS = { success: Check, warning: TriangleAlert, danger: X } as const;

/** A small engraved tag: Plex caps on a hairline cartouche. */
export function Badge({
  className,
  variant = 'default',
  icon,
  children,
  ...props
}: React.ComponentProps<'span'> & { variant?: BadgeVariant | null; icon?: React.ReactNode | false }) {
  const v = variant ?? 'default';
  const AutoIcon = icon === undefined && v in STATUS_ICONS ? STATUS_ICONS[v as keyof typeof STATUS_ICONS] : null;
  return (
    <span data-slot="lx-badge" data-variant={v} className={cn('lx-badge', className)} {...props}>
      {AutoIcon ? <AutoIcon aria-hidden /> : null}
      {icon ? icon : null}
      {children}
    </span>
  );
}
