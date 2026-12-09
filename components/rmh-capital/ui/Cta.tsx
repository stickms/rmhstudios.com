/**
 * A call to action: a label on a rule (the ledger line, styles/ui.css). `solid` is the primary, a 2px rule;
 * `line` is the secondary, a 1px rule; `text` is a bare link. Without `to` it is a button. There is no box, fill or
 * glass: on hover and keyboard focus a gradient rule draws over the resting one. `hero` marks the one largest
 * CTA of a view; it is kept as a prop but looks the same as `solid`.
 */
import type { ReactNode } from 'react';
import { CapLink } from './CapLink';
import type { CapTo } from './CapLink';

export type CtaVariant = 'solid' | 'line' | 'text';

export interface CtaProps {
  to?: CapTo;
  search?: { type?: string; program?: string };
  hash?: string;
  variant?: CtaVariant;
  /** The one hero CTA in a view. */
  hero?: boolean;
  className?: string;
  onClick?: () => void;
  children: ReactNode;
}

export function Cta({
  to,
  search,
  hash,
  variant = 'solid',
  className = '',
  onClick,
  children,
}: CtaProps) {
  const cls = `rc-cta rc-cta--${variant} ${className}`.trim();
  const inner = <span className={`rc-cta-label${variant === 'text' ? '' : ' rc-t-head'}`}>{children}</span>;
  if (!to)
    return (
      <button type="button" className={cls} onClick={onClick}>
        {inner}
      </button>
    );
  return (
    <CapLink to={to} search={search} hash={hash} className={cls} onClick={onClick}>
      {inner}
    </CapLink>
  );
}
