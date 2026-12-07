import * as React from 'react';
import type { LucideIcon } from 'lucide-react';
import { cn } from '@/lib/utils';

interface EmptyStateProps {
  /** Kept so call sites compile; the vault draws its own small arch, not an icon. */
  icon?: LucideIcon;
  title?: React.ReactNode;
  description?: React.ReactNode;
  action?: React.ReactNode;
  className?: string;
}

/** A zero state: an empty arch, a heading and one line, with the next move under it. */
export function EmptyState({ title, description, action, className }: EmptyStateProps) {
  return (
    <div data-slot="lx-empty-state" className={cn('lx-empty', className)}>
      <svg className="lx-empty__arch" viewBox="0 0 48 40" aria-hidden>
        <path d="M6 39V20a18 18 0 0 1 36 0v19" />
        <path d="M12 39V21a12 12 0 0 1 24 0v18" />
        <path d="M2 39h44M21 3h6v5h-6z" />
      </svg>
      {title ? <p className="lx-empty__title">{title}</p> : null}
      {description ? <p className="lx-empty__text">{description}</p> : null}
      {action ? <div className="lx-empty__action">{action}</div> : null}
    </div>
  );
}
