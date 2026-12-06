/**
 * RMH Datacenter — the furniture every page of the Cathedral of compute shares (rmh-datacenter.css).
 *
 * `DcLink` (one typed link for every page, the campus pages included), `Nav` with its `MenuOverlay`, `Footer`,
 * `PageWipe` (the rood-screen wipe on route change), `Cta`, `PageHero`, `SectionHead`, `Ledger` / `LedgerRow`
 * (the gilt spec table) and `Cartouche` (a framed figure). None of it uses the main site's shell, primitives or
 * tokens: this is its own site.
 *
 * Everything here renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CAMPUS_IDS } from '@/lib/datacenter/campus-ids';
import { Busbar, FrameCorners } from './ornament';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { Counter } from './motion/Counter';
import { useCampusNames } from './useCampusNames';

/** Every fixed page of the site. */
export type DcStaticTo =
  | '/rmh-datacenter'
  | '/rmh-datacenter/facilities'
  | '/rmh-datacenter/platform'
  | '/rmh-datacenter/network'
  | '/rmh-datacenter/power'
  | '/rmh-datacenter/cooling'
  | '/rmh-datacenter/sustainability'
  | '/rmh-datacenter/sla'
  | '/rmh-datacenter/tour'
  | '/rmh-datacenter/contact';
export type DcTo = DcStaticTo | `/rmh-datacenter/facilities/${string}`;

type DcLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
  to: DcTo;
  hash?: string;
  /** The contact desk to preselect (`/rmh-datacenter/contact?intent=`). */
  intent?: string;
};

/** A `Link` for any `DcTo`; a campus path becomes the typed `$campus` route, so there is one place that knows it. */
export function DcLink({ to, hash, intent, ...rest }: DcLinkProps) {
  const campus = /^\/rmh-datacenter\/facilities\/([^/]+)$/.exec(to);
  if (campus) return <Link to="/rmh-datacenter/facilities/$campus" params={{ campus: campus[1]! }} hash={hash} {...rest} />;
  if (to === '/rmh-datacenter/contact') {
    return <Link to="/rmh-datacenter/contact" search={intent ? { intent } : {}} hash={hash} {...rest} />;
  }
  return <Link to={to as DcStaticTo} hash={hash} {...rest} />;
}

interface NavItem {
  to: DcStaticTo;
  label: string;
}

/** The bar's links, in order. */
function usePrimaryNav(): NavItem[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    { to: '/rmh-datacenter/facilities', label: t('nav-campuses', { defaultValue: 'Campuses' }) },
    { to: '/rmh-datacenter/platform', label: t('tab-platform', { defaultValue: 'Platform' }) },
    { to: '/rmh-datacenter/network', label: t('tab-network', { defaultValue: 'Network' }) },
    { to: '/rmh-datacenter/power', label: t('tab-power', { defaultValue: 'Power' }) },
    { to: '/rmh-datacenter/cooling', label: t('nav-cooling', { defaultValue: 'Cooling' }) },
    { to: '/rmh-datacenter/tour', label: t('nav-tour', { defaultValue: 'Hall tour' }) },
  ];
}

/** Everything the menu overlay lists: the bar's links plus the pages that only live in the menu and the footer. */
function useAllNav(): NavItem[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    { to: '/rmh-datacenter', label: t('tab-overview', { defaultValue: 'Overview' }) },
    ...usePrimaryNav(),
    { to: '/rmh-datacenter/sustainability', label: t('nav-sustainability', { defaultValue: 'Sustainability' }) },
    { to: '/rmh-datacenter/sla', label: t('nav-sla', { defaultValue: 'Service levels' }) },
    { to: '/rmh-datacenter/contact', label: t('tab-contact', { defaultValue: 'Contact' }) },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rmh-datacenter') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/* ── controls ────────────────────────────────────────────────────────────── */

/** `gilt` is the one filled button per view; `line` the engraved outline. */
export function Cta({
  to,
  children,
  variant = 'gilt',
  intent,
  hash,
}: {
  to: DcTo;
  children: ReactNode;
  variant?: 'gilt' | 'line';
  intent?: string;
  hash?: string;
}) {
  return (
    <DcLink to={to} intent={intent} hash={hash} className={`dc-cta dc-cta-${variant}`}>
      {children}
    </DcLink>
  );
}

/** A small-capitals kicker over a heading: the marker every section opens with. */
export function SectionHead({
  kicker,
  heading,
  id,
  as: Heading = 'h2',
  lede,
}: {
  kicker: string;
  heading: string;
  id?: string;
  as?: 'h2' | 'h3';
  lede?: ReactNode;
}) {
  return (
    <Rise className="dc-head">
      <p className="dc-kicker">{kicker}</p>
      <Heading id={id} className="dc-h2">
        {heading}
      </Heading>
      {lede ? <p className="dc-lede">{lede}</p> : null}
    </Rise>
  );
}

/** The gilt spec table: a `<dl>` of labelled rows on engraved rules. */
export function Ledger({ children, className = '' }: { children: ReactNode; className?: string }) {
  return <dl className={`dc-ledger ${className}`.trim()}>{children}</dl>;
}

export function LedgerRow({ term, children }: { term: string; children: ReactNode }) {
  return (
    <div className="dc-ledger-row">
      <dt>{term}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/**
 * A figure in a cartouche. `tone="load"` glazes it amber: the site's one semantic use of colour, kept from the old
 * section — anything reporting POWER or HEAT is amber, anything reporting HEALTH is gilt, so "148 MW" and "1.12 PUE"
 * read as different kinds of number before either label does. `count` ticks a plain number up on enter.
 */
export function Cartouche({
  label,
  value,
  note,
  tone = 'health',
  count,
}: {
  label: string;
  value: string;
  note: string;
  tone?: 'health' | 'load';
  count?: { value: number; decimals?: number; prefix?: string; suffix?: string };
}) {
  return (
    <li className={`dc-cartouche${tone === 'load' ? ' is-load' : ''}`}>
      <span className="dc-cartouche-label">{label}</span>
      <span className="dc-cartouche-value">
        {count ? (
          <Counter value={count.value} decimals={count.decimals} prefix={count.prefix} suffix={count.suffix} />
        ) : (
          value
        )}
      </span>
      <span className="dc-cartouche-note">{note}</span>
    </li>
  );
}

/** A row of cartouches. */
export function Cartouches({ children }: { children: ReactNode }) {
  return (
    <Rise as="ul" stagger className="dc-cartouches">
      {children}
    </Rise>
  );
}

/** A gilded frame with filigree corners round its children (a reliquary). */
export function Frame({ children, className = '' }: { children: ReactNode; className?: string }) {
  return (
    <Draw className={`dc-frame ${className}`.trim()}>
      <FrameCorners />
      <div className="dc-frame-body">{children}</div>
    </Draw>
  );
}

/** The divider between sections, drawn in as it arrives. */
export function Divider() {
  return (
    <Draw className="dc-divider" duration={1.1}>
      <Busbar />
    </Draw>
  );
}

/**
 * The opening frame of an interior page: an arched title panel with the page's kicker, its title in display type and
 * one line under it. `art` is the page's own drawing, set beside the title.
 */
export function PageHero({
  kicker,
  title,
  line,
  art,
}: {
  kicker: string;
  title: string;
  line?: ReactNode;
  art?: ReactNode;
}) {
  return (
    <header className={`dc-phero${art ? ' has-art' : ''}`}>
      <div className="dc-wrap dc-phero-inner">
        <Rise className="dc-phero-copy">
          <p className="dc-kicker">{kicker}</p>
          <h1 className="dc-display">{title}</h1>
          {line ? <p className="dc-lede dc-illuminated">{line}</p> : null}
        </Rise>
        {art ? <div className="dc-phero-art">{art}</div> : null}
      </div>
    </header>
  );
}

/**
 * The foot of a content page: the closing line and the call to action, under a vault. Every page ends with one except
 * Contact and the status pages.
 */
export function ClosingBand({
  kicker,
  heading,
  body,
  children,
}: {
  kicker: string;
  heading: string;
  body?: string;
  children: ReactNode;
}) {
  return (
    <section className="dc-closing">
      <div className="dc-wrap">
        <Frame className="dc-closing-frame">
          <p className="dc-kicker">{kicker}</p>
          <h2 className="dc-h1">{heading}</h2>
          {body ? <p className="dc-lede">{body}</p> : null}
          <div className="dc-actions">{children}</div>
        </Frame>
      </div>
    </section>
  );
}

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * Two gilt-edged leaves that close and part once per route change, like a rood screen (520ms; a 120ms fade under
 * reduced motion, in CSS). Nothing renders on first load, so server HTML and a visit without script are never
 * covered; it removes itself when the animation ends and again on a timer, so it can never get stuck.
 */
export function PageWipe() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const first = useRef(true);
  const [key, setKey] = useState(0);

  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    setKey((k) => k + 1);
    const timer = window.setTimeout(() => setKey(0), 800);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return (
    <div key={key} className="dc-wipe" aria-hidden="true" onAnimationEnd={() => setKey(0)}>
      <span className="dc-wipe-leaf" />
      <span className="dc-wipe-leaf" />
    </div>
  );
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

export function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  /** The button that opens the menu; focus returns to it when the menu closes. */
  toggleRef?: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rmh-datacenter');
  const items = useAllNav();
  const names = useCampusNames();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves into the menu, the page behind it is inert (Tab cannot land on what the overlay covers), and focus
  // goes back to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rmhdc-root main, .rmhdc-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef?.current;
    return () => {
      behind.forEach((el) => el.removeAttribute('inert'));
      toggle?.focus();
    };
  }, [open, toggleRef]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    const prev = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.removeEventListener('keydown', onKey);
      document.body.style.overflow = prev;
    };
  }, [open, onClose]);

  return (
    <div id="dc-menu" ref={menu} className="dc-menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <div className="dc-wrap dc-menu-inner">
        <nav className="dc-menu-pages" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
          {items.map((item) => (
            <Link
              key={item.to}
              to={item.to}
              className="dc-menu-link"
              aria-current={isCurrent(pathname, item.to)}
              onClick={onClose}
            >
              {item.label}
            </Link>
          ))}
        </nav>
        <nav className="dc-menu-campuses" aria-label={t('nav-campuses', { defaultValue: 'Campuses' })}>
          <p className="dc-kicker">{t('nav-campuses', { defaultValue: 'Campuses' })}</p>
          {CAMPUS_IDS.map((id) => (
            <DcLink key={id} to={`/rmh-datacenter/facilities/${id}`} className="dc-link" onClick={onClose}>
              {names[id]}
            </DcLink>
          ))}
        </nav>
      </div>
    </div>
  );
}

/** The site's bar: brand, the primary links, the capacity call and the menu. Solid once the page scrolls. */
export function Nav() {
  const { t } = useTranslation('c-rmh-datacenter');
  const items = usePrimaryNav();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [solid, setSolid] = useState(false);
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  useEffect(() => {
    const onScroll = () => setSolid(window.scrollY > 24);
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  // A route change closes the menu.
  useEffect(() => {
    setOpen(false);
  }, [pathname]);

  return (
    <>
      <header className="dc-nav" data-solid={solid || open ? 'true' : 'false'}>
        <div className="dc-nav-inner">
          <Link className="dc-brand" to="/rmh-datacenter" aria-label={t('home-label', { defaultValue: 'RMH Datacenter home' })}>
            <svg className="dc-brand-mark" viewBox="-20 -20 40 40" aria-hidden="true" focusable="false">
              <circle r="18" />
              <circle r="11" />
              <path d="M0-18V18M-18 0H18M-12.7-12.7l25.4 25.4M12.7-12.7l-25.4 25.4" />
              <circle className="dc-brand-boss" r="4" />
            </svg>
            <span>{t('page-title', { defaultValue: 'RMH Datacenter' })}</span>
          </Link>
          <nav className="dc-nav-links" aria-label={t('nav-primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <Link key={item.to} to={item.to} className="dc-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="dc-nav-end">
            <Link className="dc-cta dc-cta-line dc-nav-cta" to="/rmh-datacenter/contact">
              {t('request-capacity', { defaultValue: 'Request capacity' })}
            </Link>
            <button
              ref={toggle}
              type="button"
              className="dc-nav-toggle"
              aria-expanded={open}
              aria-controls="dc-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('close-menu', { defaultValue: 'Close' }) : t('open-menu', { defaultValue: 'Menu' })}
            </button>
          </div>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer ──────────────────────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const pages = useAllNav().slice(1);
  return (
    <footer className="dc-footer">
      <div className="dc-wrap">
        <Divider />
        <p className="dc-footer-line">
          {t('footer-line', { defaultValue: 'We were the first tenant, so the hall is built like one.' })}
        </p>
        <div className="dc-footer-cols">
          <div className="dc-footer-col">
            <h2 className="dc-kicker">{t('footer-estate', { defaultValue: 'The estate' })}</h2>
            {CAMPUS_IDS.map((id) => (
              <DcLink key={id} to={`/rmh-datacenter/facilities/${id}`} className="dc-link">
                {names[id]}
              </DcLink>
            ))}
          </div>
          <div className="dc-footer-col">
            <h2 className="dc-kicker">{t('footer-site', { defaultValue: 'The site' })}</h2>
            {pages.map((p) => (
              <Link key={p.to} to={p.to} className="dc-link">
                {p.label}
              </Link>
            ))}
          </div>
          <div className="dc-footer-col">
            <h2 className="dc-kicker">{t('con-desks', { defaultValue: 'Desks' })}</h2>
            <a className="dc-link dc-mono" href="mailto:capacity@rmhdatacenter.com">
              capacity@rmhdatacenter.com
            </a>
            <a className="dc-link dc-mono" href="mailto:noc@rmhdatacenter.com">
              noc@rmhdatacenter.com
            </a>
            <a className="dc-link dc-mono" href="mailto:peering@rmhdatacenter.com">
              peering@rmhdatacenter.com
            </a>
          </div>
        </div>
        <div className="dc-footer-bottom">
          <span>{t('copyright', { defaultValue: '© 2026 RMH Datacenter · An RMH Studios company' })}</span>
          <Link to="/" className="dc-link">
            {t('back-to-studios', { defaultValue: '← RMH Studios' })}
          </Link>
        </div>
      </div>
    </footer>
  );
}
