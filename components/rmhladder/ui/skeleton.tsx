import * as React from 'react';
import { cn } from '@/lib/utils';

/** A still placeholder block (no shimmer): holds the content's shape so nothing shifts when it lands. */
export function Skeleton({ className, ...props }: React.ComponentProps<'div'>) {
  return <div data-slot="lx-skeleton" className={cn('lx-skeleton', className)} {...props} />;
}

export type SkeletonTextRole = 't-title' | 't-heading' | 't-body' | 't-post' | 't-prose' | 't-label' | 't-meta';

const DEFAULT_LINE_WIDTHS = ['100%', '92%', '96%', '88%', '94%', '64%'];

/** Placeholder text, one line box of the given type role per line, so the page does not jump when text lands. */
export function SkeletonText({
  variant = 't-body',
  lines = 1,
  widths,
  className,
  lineClassName,
}: {
  variant?: SkeletonTextRole;
  lines?: number;
  widths?: Array<string | number>;
  className?: string;
  lineClassName?: string;
}) {
  const ws = widths && widths.length > 0 ? widths : lines === 1 ? ['60%'] : DEFAULT_LINE_WIDTHS;
  return (
    <div data-slot="lx-skeleton-text" aria-hidden className={className}>
      {Array.from({ length: lines }, (_, i) => {
        const w = ws[Math.min(i, ws.length - 1)];
        return (
          <div key={i} className={cn(variant, 'lx-skeleton-line', lineClassName)}>
            <Skeleton className="lx-skeleton-line__bar" style={{ inlineSize: typeof w === 'number' ? `${w}px` : w }} />
          </div>
        );
      })}
    </div>
  );
}
