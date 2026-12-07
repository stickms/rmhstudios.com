/**
 * The Royal Mews' furniture (rmh-cars.css): typed links, the nav with its menu,
 * the footer, the coach-door page wipe, the gilt call to action, the framed
 * page hero, the section head and the closing band.
 *
 * Everything renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { MODEL_CLASS, MODEL_SLUGS, type ModelSlug, type PageSlug } from '@/lib/rmh-cars/site';
import { CoachWheel, Coachline, Crown, FrameOrnament } from './ornament';
import { modelCopy } from './models';
import { getRideClass } from '@/lib/rideshare/classes';

/* ── links ───────────────────────────────────────────────────────────────── */

export type CarsStaticTo = '/rmh-cars' | '/rmh-cars/models' | '/rmh-cars/ride' | '/rmh-cars/drive';
export type CarsTo = CarsStaticTo | `/rmh-cars/models/${ModelSlug}` | `/rmh-cars/${PageSlug}`;

type CarsLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & { to: CarsTo };

const STATIC: ReadonlySet<string> = new Set(['/rmh-cars', '/rmh-cars/models', '/rmh-cars/ride', '/rmh-cars/drive']);

/** A `Link` for any page of the Mews; dynamic paths become the matching `$param` route. */
export function CarsLink({ to, ...rest }: CarsLinkProps) {
  if (STATIC.has(to)) return <Link to={to as CarsStaticTo} {...rest} />;
  const model = /^\/rmh-cars\/models\/([^/]+)$/.exec(to);
  if (model) return <Link to="/rmh-cars/models/$model" params={{ model: model[1]! }} {...rest} />;
  const page = /^\/rmh-cars\/([^/]+)$/.exec(to);
  return <Link to="/rmh-cars/$page" params={{ page: page?.[1] ?? '' }} {...rest} />;
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rmh-cars') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

function useNavItems(): { to: CarsTo; label: string }[] {
  const { t } = useTranslation('c-rmh-cars');
  return [
    { to: '/rmh-cars/models', label: t('nav-showroom', { defaultValue: 'Showroom' }) },
    { to: '/rmh-cars/rideshare', label: t('nav-rideshare', { defaultValue: 'Rideshare' }) },
    { to: '/rmh-cars/fares', label: t('nav-fares', { defaultValue: 'Tariff' }) },
    { to: '/rmh-cars/safety', label: t('nav-safety', { defaultValue: 'Safety' }) },
    { to: '/rmh-cars/ownership', label: t('nav-ownership', { defaultValue: 'Ownership' }) },
    { to: '/rmh-cars/heritage', label: t('nav-heritage', { defaultValue: 'Heritage' }) },
  ];
}

/* ── controls ────────────────────────────────────────────────────────────── */

/** `gilt` is the one filled action per view; `line` the outlined one. */
export function Cta({ to, children, variant = 'gilt' }: { to: CarsTo; children: ReactNode; variant?: 'gilt' | 'line' }) {
  return (
    <CarsLink to={to} className={`rmhc-cta rmhc-cta-${variant}`}>
      {children}
    </CarsLink>
  );
}

/**
 * The opening frame of a page: a coach-door panel with gilt lining, filigree
 * corners and the crown, a wheel at each side that rolls with the page, and the
 * hammercloth fringe along its foot.
 */
export function PageHero({
  kicker,
  title,
  line,
  children,
}: {
  kicker?: string;
  title: string;
  line?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="rmhc-hero rmhc-roll">
      <CoachWheel className="rmhc-hero-wheel rmhc-hero-wheel-s" />
      <CoachWheel className="rmhc-hero-wheel rmhc-hero-wheel-e" />
      <div className="rmhc-wrap">
        <div className="rmhc-frame rmhc-hero-panel">
          <FrameOrnament crown />
          {kicker ? <p className="rmhc-kicker">{kicker}</p> : null}
          <h1 className="rmhc-display">{title}</h1>
          {line ? <p className="rmhc-lede">{line}</p> : null}
          {children ? <div className="rmhc-hero-actions">{children}</div> : null}
        </div>
      </div>
      <div className="rmhc-fringe" aria-hidden="true" />
    </section>
  );
}

/** A section's head: a small kicker, the title in display capitals, the coach line, and a lede. */
export function SectionHead({ kicker, title, lede, as: H = 'h2' }: { kicker?: string; title: string; lede?: ReactNode; as?: 'h2' | 'h3' }) {
  return (
    <header className="rmhc-sechead" data-rise="">
      {kicker ? <p className="rmhc-kicker">{kicker}</p> : null}
      <H className="rmhc-title">{title}</H>
      <Coachline />
      {lede ? <p className="rmhc-lede">{lede}</p> : null}
    </header>
  );
}

/**
 * The foot of a page: a closing line under the crown and the call(s) to action,
 * between two lanterns. The hyperspace tunnel (venture-fx) will resolve into it.
 */
export function ClosingBand({ line, body, children }: { line: string; body?: string; children: ReactNode }) {
  return (
    <section className="rmhc-closing rmhc-roll">
      <div className="rmhc-wrap rmhc-closing-inner">
        <Crown className="rmhc-closing-crown" />
        <p className="rmhc-title">{line}</p>
        {body ? <p className="rmhc-lede">{body}</p> : null}
        <div className="rmhc-hero-actions">{children}</div>
      </div>
    </section>
  );
}

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * Two lacquered coach doors close over the page and open on the next (520ms; a
 * 120ms fade under reduced motion, in CSS). Nothing renders on first load, so
 * server HTML and a no-script visit are never covered; it removes itself when
 * its animation ends and again on a timer, so it cannot stick.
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
    <div key={key} className="rmhc-wipe" aria-hidden="true" onAnimationEnd={(e) => e.target === e.currentTarget && setKey(0)}>
      <span className="rmhc-wipe-door rmhc-wipe-door-s" />
      <span className="rmhc-wipe-door rmhc-wipe-door-e" />
    </div>
  );
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

function MenuOverlay({ open, onClose, toggleRef }: { open: boolean; onClose: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-rmh-cars');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves into the menu, the page behind it is inert, focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rmhc-root main, .rmhc-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef.current;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    const prev = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      behind.forEach((el) => el.removeAttribute('inert'));
      document.removeEventListener('keydown', onKey);
      document.body.style.overflow = prev;
      toggle?.focus();
    };
  }, [open, onClose, toggleRef]);

  return (
    <div id="rmhc-menu" ref={menu} className="rmhc-menu" hidden={!open}>
      <nav className="rmhc-wrap rmhc-menu-inner" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
        <CarsLink to="/rmh-cars" className="rmhc-menu-link" aria-current={isCurrent(pathname, '/rmh-cars')} onClick={onClose}>
          {t('nav-home', { defaultValue: 'The Mews' })}
        </CarsLink>
        {items.map((item) => (
          <CarsLink key={item.to} to={item.to} className="rmhc-menu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
            {item.label}
          </CarsLink>
        ))}
        <div className="rmhc-menu-actions">
          <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
          <Cta to="/rmh-cars/drive" variant="line">
            {t('cta-drive', { defaultValue: 'Drive with us' })}
          </Cta>
        </div>
      </nav>
    </div>
  );
}

/** Clear over the hero, lacquer after 80px; hides on scroll down, returns on scroll up and on focus. */
export function Nav() {
  const { t } = useTranslation('c-rmh-cars');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [solid, setSolid] = useState(false);
  const [hidden, setHidden] = useState(false);
  const [open, setOpen] = useState(false);
  const lastY = useRef(0);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  useEffect(() => {
    lastY.current = window.scrollY;
    const onScroll = () => {
      const y = window.scrollY;
      setSolid(y > 80);
      if (y > lastY.current + 4 && y > 200) setHidden(true);
      else if (y < lastY.current - 4) setHidden(false);
      lastY.current = y;
    };
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  useEffect(() => {
    setOpen(false);
    setHidden(false);
  }, [pathname]);

  return (
    <>
      <header className="rmhc-nav" data-solid={solid || open ? 'true' : 'false'} data-hidden={hidden && !open ? 'true' : 'false'}>
        <div className="rmhc-nav-inner">
          <CarsLink to="/rmh-cars" className="rmhc-brand" aria-label={t('brand-home', { defaultValue: 'RMH Cars, the Royal Mews: home' })}>
            <Crown className="rmhc-brand-crown" />
            <span>{t('brand-name', { defaultValue: 'RMH Cars' })}</span>
          </CarsLink>
          <nav className="rmhc-nav-links" aria-label={t('nav-primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <CarsLink key={item.to} to={item.to} className="rmhc-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </CarsLink>
            ))}
          </nav>
          <div className="rmhc-nav-right">
            <CarsLink to="/rmh-cars/ride" className="rmhc-cta rmhc-cta-gilt rmhc-nav-cta" aria-current={isCurrent(pathname, '/rmh-cars/ride')}>
              {t('nav-ride', { defaultValue: 'Ride' })}
            </CarsLink>
            <CarsLink to="/rmh-cars/drive" className="rmhc-cta rmhc-cta-line rmhc-nav-cta" aria-current={isCurrent(pathname, '/rmh-cars/drive')}>
              {t('nav-drive', { defaultValue: 'Drive' })}
            </CarsLink>
            <button
              ref={toggle}
              type="button"
              className="rmhc-nav-toggle"
              aria-expanded={open}
              aria-controls="rmhc-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('menu-close', { defaultValue: 'Close' }) : t('menu-open', { defaultValue: 'Menu' })}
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
  const { t } = useTranslation('c-rmh-cars');
  return (
    <footer className="rmhc-footer">
      <div className="rmhc-fringe rmhc-fringe-top" aria-hidden="true" />
      <div className="rmhc-wrap">
        <div className="rmhc-footer-mark">
          <Crown className="rmhc-footer-crown" />
          <p className="rmhc-display rmhc-footer-name">{t('brand-name', { defaultValue: 'RMH Cars' })}</p>
          <p className="rmhc-footer-motto">{t('motto', { defaultValue: 'Coachwork for the age of the ride.' })}</p>
        </div>
        <Coachline />
        <div className="rmhc-footer-cols">
          <div className="rmhc-footer-col">
            <h2 className="rmhc-footer-h">{t('footer-showroom', { defaultValue: 'The showroom' })}</h2>
            {MODEL_SLUGS.map((slug) => (
              <CarsLink key={slug} to={`/rmh-cars/models/${slug}`} className="rmhc-link">
                {getRideClass(MODEL_CLASS[slug])?.name ?? slug} <span className="rmhc-footer-aside">{modelCopy(t, slug).epithet}</span>
              </CarsLink>
            ))}
          </div>
          <div className="rmhc-footer-col">
            <h2 className="rmhc-footer-h">{t('footer-rideshare', { defaultValue: 'Rideshare' })}</h2>
            <CarsLink to="/rmh-cars/ride" className="rmhc-link">{t('cta-ride', { defaultValue: 'Request a ride' })}</CarsLink>
            <CarsLink to="/rmh-cars/drive" className="rmhc-link">{t('cta-drive', { defaultValue: 'Drive with us' })}</CarsLink>
            <CarsLink to="/rmh-cars/rideshare" className="rmhc-link">{t('footer-how', { defaultValue: 'How it works' })}</CarsLink>
            <CarsLink to="/rmh-cars/fares" className="rmhc-link">{t('footer-fares', { defaultValue: 'The tariff' })}</CarsLink>
            <CarsLink to="/rmh-cars/safety" className="rmhc-link">{t('footer-safety', { defaultValue: 'Safety' })}</CarsLink>
          </div>
          <div className="rmhc-footer-col">
            <h2 className="rmhc-footer-h">{t('footer-house', { defaultValue: 'The house' })}</h2>
            <CarsLink to="/rmh-cars/ownership" className="rmhc-link">{t('footer-ownership', { defaultValue: 'Ownership and service' })}</CarsLink>
            <CarsLink to="/rmh-cars/heritage" className="rmhc-link">{t('footer-heritage', { defaultValue: 'Heritage' })}</CarsLink>
            <Link to="/" className="rmhc-link rmhc-footer-back">{t('footer-studios', { defaultValue: '← RMH Studios' })}</Link>
          </div>
        </div>
        <div className="rmhc-footer-bottom">
          <span>{t('copyright', { defaultValue: '© 2026 RMH Cars, a house of RMH Studios' })}</span>
          <span>
            {t('footer-note', {
              defaultValue: 'The coachbuilt fleet is a design study: riders travel in their drivers’ own cars, matched by class.',
            })}
          </span>
        </div>
      </div>
    </footer>
  );
}
