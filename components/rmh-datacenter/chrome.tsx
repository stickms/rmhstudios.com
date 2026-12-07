/**
 * RMH Datacenter: the chrome every page shares, and nothing else.
 *
 * The bar, the menu laid out as a patch panel, the footer as the panel's other end, the route-change line and the
 * `DcLink` every page links with. A page owns everything below the bar (its own ground, type and grammar, set through
 * the `--dcp-*` group in `theme.css` and its sheet in `pages/`); the chrome is the one constant, so a visitor always
 * knows which site they are on.
 *
 * Everything here renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CAMPUSES } from '@/lib/datacenter/campuses';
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
function useBarNav(): NavItem[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    { to: '/rmh-datacenter/facilities', label: t('fac-title', { defaultValue: 'Facilities' }) },
    { to: '/rmh-datacenter/power', label: t('tab-power', { defaultValue: 'Power' }) },
    { to: '/rmh-datacenter/cooling', label: t('nav-cooling', { defaultValue: 'Cooling' }) },
    { to: '/rmh-datacenter/network', label: t('tab-network', { defaultValue: 'Network' }) },
    { to: '/rmh-datacenter/platform', label: t('tab-platform', { defaultValue: 'Platform' }) },
    { to: '/rmh-datacenter/sla', label: t('nav-sla', { defaultValue: 'Service levels' }) },
    { to: '/rmh-datacenter/sustainability', label: t('nav-sustainability', { defaultValue: 'Sustainability' }) },
    { to: '/rmh-datacenter/tour', label: t('nav-tour', { defaultValue: 'Hall tour' }) },
  ];
}

/** The menu's ten page ports: the bar's links plus the overview and the contact desk. */
function useMenuNav(): NavItem[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    { to: '/rmh-datacenter', label: t('tab-overview', { defaultValue: 'Overview' }) },
    ...useBarNav(),
    { to: '/rmh-datacenter/contact', label: t('tab-contact', { defaultValue: 'Contact' }) },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rmh-datacenter') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/** The wordmark's glyph: one rack unit, two screw heads and three bars. */
function RackUnit() {
  return (
    <svg className="dcb-mark" viewBox="0 0 28 20" aria-hidden="true" focusable="false">
      <rect x="1" y="1" width="26" height="18" rx="1" />
      <circle cx="5" cy="5" r="1.4" />
      <circle cx="5" cy="15" r="1.4" />
      <circle cx="23" cy="5" r="1.4" />
      <circle cx="23" cy="15" r="1.4" />
      <path d="M9 6h10M9 10h10M9 14h10" />
    </svg>
  );
}

/** Ten segments, lit for a 0..1 ratio, printed as a number beside it (never colour alone). */
export function LedBar({ ratio, className = '' }: { ratio: number; className?: string }) {
  const lit = Math.round(Math.max(0, Math.min(1, ratio)) * 10);
  return (
    <span className={`dcb-led ${className}`.trim()} aria-hidden="true">
      {Array.from({ length: 10 }, (_, i) => (
        <i key={i} data-on={i < lit ? 'true' : 'false'} />
      ))}
    </span>
  );
}

/* ── route change ────────────────────────────────────────────────────────── */

/**
 * A 2px line that draws across the top of the viewport once per route change (180ms, CSS `scaleX`). Nothing renders on
 * first load, so server HTML is never covered; it removes itself when the animation ends and again on a timer.
 * Reduced motion: no line at all, the content swaps.
 */
export function RouteLine() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const first = useRef(true);
  const [key, setKey] = useState(0);

  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    setKey((k) => k + 1);
    const timer = window.setTimeout(() => setKey(0), 700);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return <span key={key} className="dcb-line" aria-hidden="true" onAnimationEnd={() => setKey(0)} />;
}

/* ── menu: a 24-port patch panel ─────────────────────────────────────────── */

/** Unpatched ports: the panel has twenty-four, and the estate does not fill them. */
function Blanks({ n }: { n: number }) {
  return (
    <>
      {Array.from({ length: n }, (_, i) => (
        <span key={i} className="dcb-port dcb-port-blank" aria-hidden="true" />
      ))}
    </>
  );
}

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
  const items = useMenuNav();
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
    <div id="dcb-menu" ref={menu} className="dcb-menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <div className="dcb-panel">
        <p className="dcb-label">{t('menu-campus-ports', { defaultValue: 'Campus ports: committed capacity' })}</p>
        <nav className="dcb-ports dcb-ports-campus" aria-label={t('nav-campuses', { defaultValue: 'Campuses' })}>
          {CAMPUSES.map((c) => (
            <DcLink
              key={c.id}
              to={`/rmh-datacenter/facilities/${c.id}`}
              className="dcb-port"
              aria-current={isCurrent(pathname, `/rmh-datacenter/facilities/${c.id}`)}
              onClick={onClose}
              style={{ ['--dcb-campus' as string]: `var(--dcb-c-${c.id.slice(0, 3)})` }}
            >
              <span className="dcb-port-code">{c.code}</span>
              <span className="dcb-port-name">{names[c.id]}</span>
              <LedBar ratio={c.committed} />
              <span className="dcb-port-num">{Math.round(c.committed * 100)}%</span>
            </DcLink>
          ))}
        </nav>
        <p className="dcb-label">{t('menu-page-ports', { defaultValue: 'Page ports' })}</p>
        <nav className="dcb-ports dcb-ports-page" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
          {items.map((item, i) => (
            <Link
              key={item.to}
              to={item.to}
              className="dcb-port dcb-port-page"
              aria-current={isCurrent(pathname, item.to)}
              onClick={onClose}
            >
              <span className="dcb-port-code">{String(i + 1).padStart(2, '0')}</span>
              <span className="dcb-port-name">{item.label}</span>
            </Link>
          ))}
          <Blanks n={2} />
        </nav>
        <div className="dcb-run" aria-hidden="true" />
        <Link className="dcb-request dcb-request-menu" to="/rmh-datacenter/contact" onClick={onClose}>
          {t('request-capacity', { defaultValue: 'Request capacity' })}
        </Link>
      </div>
    </div>
  );
}

/* ── bar ─────────────────────────────────────────────────────────────────── */

export function Nav() {
  const { t } = useTranslation('c-rmh-datacenter');
  const items = useBarNav();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  // A route change closes the menu.
  useEffect(() => {
    setOpen(false);
  }, [pathname]);

  return (
    <>
      <header className="dcb-bar">
        <Link className="dcb-brand" to="/rmh-datacenter" aria-label={t('home-label', { defaultValue: 'RMH Datacenter home' })}>
          <RackUnit />
          <span className="dcb-word">
            <b>RMH</b>
            <span>DATACENTER</span>
          </span>
        </Link>
        <nav className="dcb-links" aria-label={t('nav-primary-label', { defaultValue: 'Primary' })}>
          {items.map((item) => (
            <Link key={item.to} to={item.to} className="dcb-link" aria-current={isCurrent(pathname, item.to)}>
              {item.label}
            </Link>
          ))}
        </nav>
        <div className="dcb-end">
          <Link className="dcb-request" to="/rmh-datacenter/contact">
            {t('request-capacity', { defaultValue: 'Request capacity' })}
          </Link>
          <button
            ref={toggle}
            type="button"
            className="dcb-toggle"
            aria-expanded={open}
            aria-controls="dcb-menu"
            onClick={() => setOpen((o) => !o)}
          >
            {open ? t('close-menu', { defaultValue: 'Close' }) : t('open-menu', { defaultValue: 'Menu' })}
          </button>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer: the other end of the patch panel ────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  return (
    <footer className="dcb-foot">
      <div className="dcb-foot-in">
        <nav className="dcb-foot-ports" aria-label={t('footer-estate', { defaultValue: 'The estate' })}>
          {CAMPUSES.map((c) => (
            <DcLink
              key={c.id}
              to={`/rmh-datacenter/facilities/${c.id}`}
              className="dcb-port dcb-port-foot"
              style={{ ['--dcb-campus' as string]: `var(--dcb-c-${c.id.slice(0, 3)})` }}
            >
              <span className="dcb-port-code">{c.code}</span>
              <span className="dcb-port-name">{names[c.id]}</span>
            </DcLink>
          ))}
        </nav>
        <div className="dcb-desks">
          <h2 className="dcb-label">{t('con-desks', { defaultValue: 'Desks' })}</h2>
          <ul>
            <li>
              <span>{t('con-desk-capacity', { defaultValue: 'Capacity' })}</span>
              <a href="mailto:capacity@rmhdatacenter.com">capacity@rmhdatacenter.com</a>
            </li>
            <li>
              <span>{t('con-desk-noc', { defaultValue: 'NOC (24/7)' })}</span>
              <a href="mailto:noc@rmhdatacenter.com">noc@rmhdatacenter.com</a>
            </li>
            <li>
              <span>{t('con-desk-peering', { defaultValue: 'Peering' })}</span>
              <a href="mailto:peering@rmhdatacenter.com">peering@rmhdatacenter.com</a>
            </li>
            <li>
              <span>{t('con-desk-abuse', { defaultValue: 'Abuse' })}</span>
              <a href="mailto:abuse@rmhdatacenter.com">abuse@rmhdatacenter.com</a>
            </li>
          </ul>
        </div>
        <div className="dcb-foot-base">
          <span>{t('copyright', { defaultValue: '© 2026 RMH Datacenter · An RMH Studios company' })}</span>
          <Link to="/privacy">{t('footer-privacy', { defaultValue: 'Privacy' })}</Link>
          <Link to="/terms">{t('footer-terms', { defaultValue: 'Terms' })}</Link>
          <Link to="/">{t('back-to-studios', { defaultValue: '← RMH Studios' })}</Link>
        </div>
      </div>
    </footer>
  );
}
