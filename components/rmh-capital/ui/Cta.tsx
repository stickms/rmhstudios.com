/**
 * A call to action: a pill with a drawn arrow (never a typed glyph) that slides 4px on hover. `solid` is the one
 * filled button in a view, `line` is outlined, `text` is a bare link with the arrow. Without `to` it is a button.
 */
import type { ReactNode } from 'react';
import { CapLink } from './CapLink';
import type { CapTo } from './CapLink';

export type CtaVariant = 'solid' | 'line' | 'text';

export interface CtaProps {
  to?: CapTo;
  search?: { type?: string };
  hash?: string;
  variant?: CtaVariant;
  className?: string;
  onClick?: () => void;
  children: ReactNode;
}

export function CtaArrow() {
  return (
    <svg className="rc-cta-arrow" viewBox="0 0 18 12" aria-hidden="true" focusable="false">
      <path d="M0 6h15.5M11 1.5 15.5 6 11 10.5" fill="none" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function Cta({ to, search, hash, variant = 'solid', className = '', onClick, children }: CtaProps) {
  const cls = `rc-cta rc-cta--${variant} ${className}`.trim();
  const inner = (
    <>
      <span className="rc-cta-label">{children}</span>
      <CtaArrow />
    </>
  );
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
