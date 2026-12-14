import * as React from 'react';
import type { LucideIcon } from 'lucide-react';

import { cn } from '@/lib/utils';

interface EmptyStateProps {
  icon?: LucideIcon;
  title?: React.ReactNode;
  description?: React.ReactNode;
  action?: React.ReactNode;
  className?: string;
}

/**
 * Canonical empty / zero-state block: a heading and one line, with the next move under it. No medallion and no icon:
 * the words say what is missing. `icon` stays in the API so existing call sites compile; it is not drawn. A plain-text
 * title is also handed to the stylesheet as `data-echo`, which the site tier (components/ui/liquid.css, Broadsheet)
 * repeats above it as outlined words; the echo is decoration and is never read out.
 */
export function EmptyState({ title, description, action, className }: EmptyStateProps) {
  const echo = typeof title === 'string' && title.length <= 48 ? title : undefined;
  return (
    <div data-slot="empty-state" data-echo={echo} className={cn('flex flex-col items-start gap-2 py-8', className)}>
      {title ? <p className="t-heading text-site-text">{title}</p> : null}
      {description ? <p className="t-body max-w-prose text-site-text-muted">{description}</p> : null}
      {action ? <div className="mt-2">{action}</div> : null}
    </div>
  );
}
