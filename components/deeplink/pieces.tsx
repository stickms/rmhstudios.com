/**
 * RMH Deeplink's lapis pieces: counted ornament, the vellum plate and the title band. Everything renders complete in
 * server HTML.
 */
import { useEffect, useRef, useState, type ReactNode } from 'react';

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
 * The page's title band: a white card holding the eyebrow, the h1 and the lede. The card is what the walk's room panel
 * grows into (`.dl-band-card` carries the shared `view-transition-name`). `align` and `size` are kept for the page sheets.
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
      <div className="dl-band-card">
        {eyebrow ? <p className="dl-band-eyebrow dl-sc">{eyebrow}</p> : null}
        <h1 id={id} className="dl-band-title">
          {title}
        </h1>
        {lede ? <p className="dl-band-lede">{lede}</p> : null}
        {children}
      </div>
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

/**
 * A sideways scroller for what is wider than its column (a block equation, a chart under 460px): shadows at the ends say
 * there is more (`.dl-scroll`), and once it really overflows it takes a tab stop and a name so a keyboard reader can pan it.
 */
export function Scroller({ label, className = '', children }: { label: string; className?: string; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const [overflows, setOverflows] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setOverflows(el.scrollWidth > el.clientWidth + 1);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return (
    <div
      ref={ref}
      className={`dl-scroll ${className}`.trim()}
      data-overflow={overflows || undefined}
      tabIndex={overflows ? 0 : undefined}
      role={overflows ? 'group' : undefined}
      aria-label={overflows ? label : undefined}
    >
      {children}
    </div>
  );
}
