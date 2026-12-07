/**
 * RMH Deeplink's lapis pieces: counted ornament, the vellum plate and the title band. Everything renders complete in
 * server HTML.
 */
import type { ReactNode } from 'react';

/** A counted piece of ornament: a found picture printed through a mask in gilt (deeplink.css, `.dl-orn`). */
export function Ornament({ kind, className = '' }: { kind: 'corner' | 'rosette' | 'vine' | 'astrolabe'; className?: string }) {
  return <span className={`dl-orn dl-orn-${kind} ${className}`} data-dl-ornament={kind} aria-hidden="true" />;
}

/** A vellum (or buff) leaf laid on the lapis, with the double gilt frame and corner sprigs at the two top corners. */
export function Plate({
  children,
  className = '',
  leaf = 'vellum',
  as: Tag = 'div',
  ...rest
}: {
  children: ReactNode;
  className?: string;
  leaf?: 'vellum' | 'buff';
  as?: 'div' | 'section' | 'figure' | 'article';
} & React.HTMLAttributes<HTMLElement>) {
  return (
    <Tag className={`dl-plate ${className}`} data-dl-leaf={leaf} {...rest}>
      <Ornament kind="corner" />
      <Ornament kind="corner" className="dl-orn-end" />
      {children}
    </Tag>
  );
}

/**
 * The page's title band: open lapis above the object, holding the h1 in the display face, flat gilt. `align` and `size`
 * give each page its own silhouette (scheme 1.6).
 */
export function TitleBand({
  title,
  eyebrow,
  lede,
  align = 'start',
  size = 'md',
  id,
  className = '',
  children,
}: {
  title: ReactNode;
  eyebrow?: ReactNode;
  lede?: ReactNode;
  align?: 'start' | 'end' | 'center';
  size?: 'sm' | 'md' | 'lg' | 'xl';
  id?: string;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <header className={`dl-band dl-band-${size} ${className}`} data-align={align}>
      {eyebrow ? <p className="dl-band-eyebrow dl-sc">{eyebrow}</p> : null}
      <h1 id={id} className="dl-band-title">
        {title}
      </h1>
      {lede ? <p className="dl-band-lede">{lede}</p> : null}
      {children}
    </header>
  );
}

/** Two segments of one control, `aria-pressed`, the pressed one filled and marked with a check (Chart/List, Cabinet/List). */
export function ViewToggle<T extends string>({
  label,
  value,
  options,
  onChange,
  className = '',
}: {
  label: string;
  value: T;
  options: readonly { id: T; label: string }[];
  onChange: (id: T) => void;
  className?: string;
}) {
  return (
    <div className={`dl-toggle ${className}`} role="group" aria-label={label}>
      {options.map((o) => (
        <button key={o.id} type="button" className="dl-toggle-btn" aria-pressed={value === o.id} onClick={() => onChange(o.id)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}
