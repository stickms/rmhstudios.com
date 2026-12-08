/**
 * A call to action: a pill with a drawn arrow (never a typed glyph) that slides 4px on hover. `solid` is the one
 * filled button in a view, `line` is the outlined one, `text` is a bare link with the arrow. Without `to` it is a
 * button. `solid` and `line` are glass controls (glass/): frosted from the server, refracting after hydration where
 * the browser can. `hero` marks the single largest CTA of a view, which gets a faint colour fringe at its rim.
 */
import { useRef } from 'react';
import type { ReactNode } from 'react';
import { glassClass } from '../glass/Glass';
import { useGlass } from '../glass/useGlass';
import { CapLink } from './CapLink';
import type { CapTo } from './CapLink';

export type CtaVariant = 'solid' | 'line' | 'text';

export interface CtaProps {
  to?: CapTo;
  search?: { type?: string };
  hash?: string;
  variant?: CtaVariant;
  /** The one hero CTA in a view (adds chromatic aberration to its refraction). */
  hero?: boolean;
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

export function Cta({
  to,
  search,
  hash,
  variant = 'solid',
  hero = false,
  className = '',
  onClick,
  children,
}: CtaProps) {
  const glass = variant !== 'text';
  const ref = useRef<HTMLAnchorElement & HTMLButtonElement>(null);
  useGlass(ref, glass ? (hero ? 'cta-hero' : 'control') : null);
  const cls = `rc-cta rc-cta--${variant}${glass ? ` ${glassClass(variant)}` : ''} ${className}`.trim();
  const inner = (
    <>
      <span className="rc-cta-label">{children}</span>
      <CtaArrow />
    </>
  );
  if (!to)
    return (
      <button ref={ref} type="button" className={cls} onClick={onClick}>
        {inner}
      </button>
    );
  return (
    <CapLink ref={ref} to={to} search={search} hash={hash} className={cls} onClick={onClick}>
      {inner}
    </CapLink>
  );
}
