/**
 * The Royal Mews' furniture (rmh-cars.css). The chrome (coach-black bar, door menu,
 * livery-board footer, door page wipe) is the brand thread every page carries, and the
 * gilt call to action is shared by the pages that use it.
 *
 * Everything renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { MODEL_CLASS, MODEL_SLUGS, type ModelSlug, type PageSlug } from '@/lib/rmh-cars/site';
import { Crown } from './ornament';
import { isStill } from './motion/still';
import { modelCopy } from './models';
import { getRideClass } from '@/lib/rideshare/classes';
import { FARE_RATES, formatUsd } from '@/lib/rideshare/geo';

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

type Glyph = 'mews' | 'showroom' | 'rideshare' | 'tariff' | 'safety' | 'ownership' | 'heritage';

function useNavItems(): { to: CarsTo; label: string; glyph: Glyph }[] {
  const { t } = useTranslation('c-rmh-cars');
  return [
    { to: '/rmh-cars/models', label: t('nav-showroom', { defaultValue: 'Showroom' }), glyph: 'showroom' },
    { to: '/rmh-cars/rideshare', label: t('nav-rideshare', { defaultValue: 'Rideshare' }), glyph: 'rideshare' },
    { to: '/rmh-cars/fares', label: t('nav-fares', { defaultValue: 'Tariff' }), glyph: 'tariff' },
    { to: '/rmh-cars/safety', label: t('nav-safety', { defaultValue: 'Safety' }), glyph: 'safety' },
    { to: '/rmh-cars/ownership', label: t('nav-ownership', { defaultValue: 'Ownership' }), glyph: 'ownership' },
    { to: '/rmh-cars/heritage', label: t('nav-heritage', { defaultValue: 'Heritage' }), glyph: 'heritage' },
  ];
}

/** Each page's figure in the menu, drawn in gilt line on a 32-unit grid: the figure its page is built round. */
const GLYPH_PATHS: Record<Glyph, string> = {
  // the arched coach-house door
  mews: 'M8 28V14a8 8 0 0 1 16 0v14M16 6v22M8 28h16',
  // the drawing office's set square and rule
  showroom: 'M6 26V6l20 20H6ZM11 21v-5l5 5h-5M6 29h20',
  // the hire coach's spoked wheel
  rideshare:
    'M16 5a11 11 0 1 0 0 22a11 11 0 1 0 0-22ZM16 13a3 3 0 1 0 0 6a3 3 0 1 0 0-6ZM16 5v8M16 19v8M5 16h8M19 16h8',
  // the fare meter's flag
  tariff: 'M7 27V5M7 6h16l-4 5 4 5H7M4 27h10',
  // the road sign on its post
  safety: 'M16 4l10 10-10 10L6 14 16 4ZM16 24v5M12 29h8',
  // the coach-house key
  ownership: 'M10 5a5 5 0 1 0 0 10a5 5 0 1 0 0-10ZM13.5 13.5L27 27M22 22l3-3M25 25l3-3',
  // the milestone
  heritage: 'M9 28V12a7 7 0 0 1 14 0v16M6 28h20M13 16h6M13 20h6',
};

function MenuGlyph({ glyph }: { glyph: Glyph }) {
  return (
    <svg className="rmhc-menu-glyph" viewBox="0 0 32 32" aria-hidden="true" focusable="false">
      <path d={GLYPH_PATHS[glyph]} />
    </svg>
  );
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

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * The coach door, how a Cars page arrives and how one page becomes the next. The leaves move on the compositor
 * (transform only), and their resting state is open, so a visit without script or without animations is never covered.
 * Under Still (the Globe setting, or the OS preference) neither renders: the page is simply there.
 *
 * On arrival (a direct load, or entering the site from elsewhere) the two leaves stand shut in the chrome colour, hold
 * 80ms and part on the door curve (`rmhc-arrive`, --c-t-door). It removes itself when the leaves have parted, and again
 * on a timer.
 *
 * A navigation inside the site runs in two halves so the doors always hide the swap. They close (110ms) the moment the
 * URL moves, then stay shut until the new page has committed (the router's resolved location reaches the new path) and
 * painted (two animation frames later), and only then open (130ms). A single 240ms keyframe ran on the compositor ahead
 * of the route commit, so on a busy main thread the doors opened on the old page and the new one arrived as a cut after
 * them. If the page takes longer than `WIPE_HOLD_MAX_MS` the doors open anyway, so a slow load never leaves them shut.
 * The open removes the wipe when it ends (with a 600ms backstop counted from the open, not from the close).
 */
export const WIPE_HOLD_MAX_MS = 2500;

export function PageWipe() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const rendered = useRouterState({ select: (s) => (s.resolvedLocation ?? s.location).pathname });
  // The path the doors last answered: compared, not a first-run flag, so a re-run of the effect on the same path
  // (React's development double mount) never plays a wipe on load.
  const shown = useRef(pathname);
  const [arrive, setArrive] = useState(true);
  const [key, setKey] = useState(0);
  const [shut, setShut] = useState(false);
  const [open, setOpen] = useState(false);
  const [target, setTarget] = useState<string | null>(null);

  useEffect(() => {
    if (isStill()) {
      setArrive(false);
      return;
    }
    const timer = window.setTimeout(() => setArrive(false), 900);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (shown.current === pathname) return;
    shown.current = pathname;
    setArrive(false);
    if (isStill()) return;
    setKey((k) => k + 1);
    setShut(false);
    setOpen(false);
    setTarget(pathname);
    const force = window.setTimeout(() => setOpen(true), WIPE_HOLD_MAX_MS);
    return () => window.clearTimeout(force);
  }, [pathname]);

  // The open removes the wipe when it ends; this is the backstop if its animationend never comes.
  useEffect(() => {
    if (!open) return;
    const done = window.setTimeout(() => setKey(0), 600);
    return () => window.clearTimeout(done);
  }, [open, key]);

  // Open only once the doors are shut and the new page has committed and painted.
  useEffect(() => {
    if (!key || !shut || open || rendered !== target) return;
    let raf = requestAnimationFrame(() => {
      raf = requestAnimationFrame(() => setOpen(true));
    });
    return () => cancelAnimationFrame(raf);
  }, [key, shut, open, rendered, target]);

  if (arrive) {
    return (
      <div
        className="rmhc-wipe rmhc-arrive"
        aria-hidden="true"
        onAnimationEnd={(e) => e.animationName === 'rmhc-wipe-open' && setArrive(false)}
      >
        <span className="rmhc-wipe-door rmhc-wipe-door-s" />
        <span className="rmhc-wipe-door rmhc-wipe-door-e" />
      </div>
    );
  }
  if (key === 0) return null;
  return (
    <div
      key={key}
      className="rmhc-wipe"
      data-phase={open ? 'open' : 'close'}
      aria-hidden="true"
      onAnimationEnd={(e) => {
        if (e.animationName === 'rmhc-wipe-close') setShut(true);
        else if (e.animationName === 'rmhc-wipe-open') setKey(0);
      }}
    >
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
          <MenuGlyph glyph="mews" />
          {t('nav-home', { defaultValue: 'The Mews' })}
        </CarsLink>
        {items.map((item) => (
          <div key={item.to} className="rmhc-menu-group">
            <CarsLink to={item.to} className="rmhc-menu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
              <MenuGlyph glyph={item.glyph} />
              {item.label}
            </CarsLink>
            {item.to === '/rmh-cars/models' ? (
              <ul className="rmhc-menu-models">
                {MODEL_SLUGS.map((slug) => (
                  <li key={slug}>
                    <CarsLink to={`/rmh-cars/models/${slug}`} className="rmhc-menu-model" onClick={onClose}>
                      <span>{getRideClass(MODEL_CLASS[slug])?.name ?? slug}</span>
                      <span className="rmhc-menu-epithet">{modelCopy(t, slug).epithet}</span>
                    </CarsLink>
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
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

/** The coach-black bar: always solid, a gilt hairline under it, the same on every page. */
export function Nav() {
  const { t } = useTranslation('c-rmh-cars');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  useEffect(() => {
    setOpen(false);
  }, [pathname]);

  return (
    <>
      <header className="rmhc-nav">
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

/* ── footer: the livery board ─────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <footer className="rmhc-footer">
      <div className="rmhc-wrap rmhc-livery">
        <p className="rmhc-livery-h">{t('footer-showroom', { defaultValue: 'The showroom' })}</p>
        <ul className="rmhc-livery-models">
          {MODEL_SLUGS.map((slug) => (
            <li key={slug}>
              <CarsLink to={`/rmh-cars/models/${slug}`} className="rmhc-link">
                {getRideClass(MODEL_CLASS[slug])?.name ?? slug} <span className="rmhc-footer-aside">{modelCopy(t, slug).epithet}</span>
              </CarsLink>
            </li>
          ))}
        </ul>
        <p className="rmhc-livery-tariff" dir="auto">
          <CarsLink to="/rmh-cars/fares" className="rmhc-link">
            {t('footer-tariff-line', {
              defaultValue: 'The tariff: {{base}} + {{perKm}} a km + {{perMin}} a minute, times the class, never less than {{min}}.',
              base: formatUsd(FARE_RATES.baseCents),
              perKm: formatUsd(FARE_RATES.perKmCents),
              perMin: formatUsd(FARE_RATES.perMinCents),
              min: formatUsd(FARE_RATES.minimumCents),
            })}
          </CarsLink>
        </p>
        <nav className="rmhc-livery-links" aria-label={t('footer-nav-label', { defaultValue: 'The Mews' })}>
          <CarsLink to="/rmh-cars/ride" className="rmhc-link">{t('cta-ride', { defaultValue: 'Request a ride' })}</CarsLink>
          <CarsLink to="/rmh-cars/drive" className="rmhc-link">{t('cta-drive', { defaultValue: 'Drive with us' })}</CarsLink>
          <CarsLink to="/rmh-cars/rideshare" className="rmhc-link">{t('footer-how', { defaultValue: 'How it works' })}</CarsLink>
          <CarsLink to="/rmh-cars/safety" className="rmhc-link">{t('footer-safety', { defaultValue: 'Safety' })}</CarsLink>
          <CarsLink to="/rmh-cars/ownership" className="rmhc-link">{t('footer-ownership', { defaultValue: 'Ownership and service' })}</CarsLink>
          <CarsLink to="/rmh-cars/heritage" className="rmhc-link">{t('footer-heritage', { defaultValue: 'Heritage' })}</CarsLink>
          <Link to="/" className="rmhc-link rmhc-footer-back">{t('footer-studios', { defaultValue: '← RMH Studios' })}</Link>
        </nav>
        <div className="rmhc-footer-bottom">
          <span>{t('copyright', { defaultValue: '© 2026 RMH Cars, a house of RMH Studios' })}</span>
          <span>
            {t('footer-note-v2', {
              defaultValue: 'Riders travel in their drivers’ own cars, matched by class.',
            })}
          </span>
        </div>
      </div>
    </footer>
  );
}
