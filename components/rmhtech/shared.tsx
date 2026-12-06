/**
 * Adaptive Intelligence ("Theatrum Machinae Cerebri") — the microsite's furniture:
 * the nav and its menu overlay, the footer, the page bloom on route change,
 * buttons, the page hero, plate headings and the closing band. Styles live in rmhtech.css under
 * `.tmc-root`. Everything renders complete in server HTML; scripts only add
 * behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Frame, Gear, GiltMark, Neuron } from './ornament/Specimens';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';

/** Every fixed page of the microsite. Model and simulation pages go through `Cta`'s `modelId` and `simId`. */
export type AiTo =
  | '/adaptive-intelligence'
  | '/adaptive-intelligence/emulator'
  | '/adaptive-intelligence/models'
  | '/adaptive-intelligence/simulations'
  | '/adaptive-intelligence/compute'
  | '/adaptive-intelligence/neuromorphic'
  | '/adaptive-intelligence/ledger'
  | '/adaptive-intelligence/method'
  | '/adaptive-intelligence/open-problems'
  | '/adaptive-intelligence/ethics'
  | '/adaptive-intelligence/careers'
  | '/adaptive-intelligence/contact';

export const ACCESS_EMAIL = 'info@rmhstudios.com';
export const CAREERS_EMAIL = 'careers@rmhstudios.com';

function useNavItems(): { to: AiTo; label: string }[] {
  const { t } = useTranslation('c-rmhtech');
  return [
    { to: '/adaptive-intelligence/emulator', label: t('nav.emulator', { defaultValue: 'Emulator' }) },
    { to: '/adaptive-intelligence/models', label: t('nav.models', { defaultValue: 'Models' }) },
    { to: '/adaptive-intelligence/simulations', label: t('nav.simulations', { defaultValue: 'Simulations' }) },
    { to: '/adaptive-intelligence/compute', label: t('nav.compute', { defaultValue: 'Compute' }) },
    { to: '/adaptive-intelligence/neuromorphic', label: t('nav.neuromorphic', { defaultValue: 'Neuromorphic' }) },
    { to: '/adaptive-intelligence/ledger', label: t('nav.ledger', { defaultValue: 'Ledger' }) },
    { to: '/adaptive-intelligence/method', label: t('nav.method', { defaultValue: 'Validation' }) },
    { to: '/adaptive-intelligence/open-problems', label: t('nav.open-problems', { defaultValue: 'Open problems' }) },
    { to: '/adaptive-intelligence/ethics', label: t('nav.ethics', { defaultValue: 'Ethics' }) },
    { to: '/adaptive-intelligence/careers', label: t('nav.careers', { defaultValue: 'Careers' }) },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  const clean = pathname.replace(/\/+$/, '') || '/';
  return clean === to || clean.startsWith(`${to}/`) ? 'page' : undefined;
}

/* ── controls ────────────────────────────────────────────────────────────── */

/** `lume` is the one bright button per view; `line` is the quiet one. */
export function Cta({
  to = '/adaptive-intelligence',
  modelId,
  simId,
  children,
  variant = 'lume',
}: {
  to?: AiTo;
  /** Link to a model page instead of a fixed page. */
  modelId?: ModelId;
  /** Link to a simulation study instead of a fixed page. */
  simId?: SimulationId;
  children: ReactNode;
  variant?: 'lume' | 'line';
}) {
  const className = `k-cta k-cta--${variant}`;
  if (modelId)
    return (
      <Link to="/adaptive-intelligence/models/$model" params={{ model: modelId }} className={className}>
        <span>{children}</span>
      </Link>
    );
  if (simId)
    return (
      <Link to="/adaptive-intelligence/simulations/$simulation" params={{ simulation: simId }} className={className}>
        <span>{children}</span>
      </Link>
    );
  return (
    <Link to={to} className={className}>
      <span>{children}</span>
    </Link>
  );
}

/** The stagger index for a first-screen element's CSS entrance. */
export const inStyle = (i: number) => ({ '--k-i': i }) as CSSProperties;

/* ── headings ────────────────────────────────────────────────────────────── */

/**
 * A section heading set like a plate in an engraved atlas of automata: the plate
 * number in Roman numerals, a Latin tag, then the heading and an optional lede.
 */
export function PlateHead({
  plate,
  family,
  title,
  lede,
  as: H = 'h2',
  id,
}: {
  plate: string;
  family: string;
  title: ReactNode;
  lede?: ReactNode;
  as?: 'h1' | 'h2';
  id?: string;
}) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <header className="k-plate" data-rise="">
      <p className="k-plate-no">
        <span>{t('plate', { defaultValue: 'Plate {{n}}', n: plate })}</span>
        <span className="k-plate-family" lang="la">
          {family}
        </span>
      </p>
      <H className="k-section" id={id}>
        {title}
      </H>
      {lede ? <p className="k-lede">{lede}</p> : null}
    </header>
  );
}

/**
 * The opening frame of an interior page: a brass cartouche around the title and
 * one line, with the page's drawing beside it. The entrance is CSS, so it runs
 * from first paint without waiting for scripts.
 */
export function PageHero({
  plate,
  family,
  title,
  line,
  specimen,
  children,
}: {
  plate: string;
  family: string;
  title: ReactNode;
  line: ReactNode;
  specimen: ReactNode;
  children?: ReactNode;
}) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-phero">
      <div className="k-phero-specimen" aria-hidden="true">
        {specimen}
      </div>
      <div className="k-wrap k-phero-grid">
        <Frame className="k-phero-frame">
          <p className="k-plate-no k-in" style={inStyle(0)}>
            <span>{t('plate', { defaultValue: 'Plate {{n}}', n: plate })}</span>
            <span className="k-plate-family" lang="la">
              {family}
            </span>
          </p>
          <h1 className="k-display k-in" style={inStyle(1)}>
            {title}
          </h1>
          <p className="k-lede k-in" style={inStyle(2)}>
            {line}
          </p>
          {children ? (
            <div className="k-actions k-in" style={inStyle(3)}>
              {children}
            </div>
          ) : null}
        </Frame>
      </div>
    </section>
  );
}

/**
 * The foot of a page: gears turning down into the dark, the closing line and
 * the call to action. (The hyperspace descent from the shared effects kit will
 * take over this band in a later pass; this is its designed static state.)
 */
export function ClosingBand({ line, body, children }: { line: ReactNode; body?: ReactNode; children: ReactNode }) {
  return (
    <section className="k-close">
      <div className="k-close-medusae" aria-hidden="true">
        <Gear teeth={20} className="k-close-m k-close-m--a" />
        <Neuron seed={11} depth={3} className="k-close-m k-close-m--b" />
        <Gear teeth={30} spokes={8} className="k-close-m k-close-m--c" />
      </div>
      <div className="k-wrap k-close-inner" data-rise="">
        <p className="k-section k-close-line">{line}</p>
        {body ? <p className="k-lede">{body}</p> : null}
        <div className="k-actions">{children}</div>
      </div>
    </section>
  );
}

/* ── page bloom ──────────────────────────────────────────────────────────── */

/**
 * On a route change the lacquer closes over the old page and opens on the new one
 * through a widening circle, like the iris of a stage lantern (500ms; a
 * 120ms fade under reduced motion, in CSS). Nothing renders on first load, so
 * server HTML is never covered; it removes itself when the animation ends and
 * again on a timer, so it can never stick.
 */
export function PageBloom() {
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
  return <div key={key} className="k-bloom" aria-hidden="true" onAnimationEnd={() => setKey(0)} />;
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rmhtech');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves into the menu, the page behind is inert, and focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.tmc-root main, .tmc-root footer'));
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
    <div id="tmc-menu" ref={menu} className="k-menu" hidden={!open}>
      <div className="k-menu-specimen" aria-hidden="true">
        <Gear teeth={28} spokes={8} />
      </div>
      <nav className="k-wrap k-menu-inner" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
        <Link
          to="/adaptive-intelligence"
          className="k-menu-link"
          aria-current={pathname.replace(/\/+$/, '') === '/adaptive-intelligence' ? 'page' : undefined}
          onClick={onClose}
        >
          {t('nav.home', { defaultValue: 'Home' })}
        </Link>
        {items.map((item) => (
          <Link
            key={item.to}
            to={item.to}
            className="k-menu-link"
            aria-current={isCurrent(pathname, item.to)}
            onClick={onClose}
          >
            {item.label}
          </Link>
        ))}
        <Link to="/adaptive-intelligence/contact" className="k-cta k-cta--lume k-menu-cta" onClick={onClose}>
          <span>{t('request-access', { defaultValue: 'Request access' })}</span>
        </Link>
      </nav>
    </div>
  );
}

/** Clear over the hero, a dark glass bar after 60px; hides on scroll down and returns on scroll up. */
export function Nav() {
  const { t } = useTranslation('c-rmhtech');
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
      setSolid(y > 60);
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
      <header
        className="k-nav"
        data-solid={solid || open ? 'true' : 'false'}
        data-hidden={hidden && !open ? 'true' : 'false'}
      >
        <div className="k-nav-inner">
          <Link
            className="k-brand"
            to="/adaptive-intelligence"
            aria-label={t('ai-home', { defaultValue: 'Adaptive Intelligence home' })}
          >
            <GiltMark className="k-brand-mark" />
            <span className="k-brand-name">Adaptive Intelligence</span>
          </Link>
          <nav className="k-nav-links" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {items.slice(0, 6).map((item) => (
              <Link key={item.to} to={item.to} className="k-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="k-nav-right">
            <Link className="k-cta k-cta--line k-nav-cta" to="/adaptive-intelligence/contact">
              <span>{t('request-access', { defaultValue: 'Request access' })}</span>
            </Link>
            <button
              ref={toggle}
              type="button"
              className="k-nav-toggle"
              aria-expanded={open}
              aria-controls="tmc-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('nav.close', { defaultValue: 'Close' }) : t('nav.open', { defaultValue: 'Menu' })}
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
  const { t } = useTranslation('c-rmhtech');
  return (
    <footer className="k-footer">
      <div className="k-wrap">
        <div className="k-footer-top">
          <div className="k-footer-brand">
            <Link
              className="k-brand"
              to="/adaptive-intelligence"
              aria-label={t('ai-home', { defaultValue: 'Adaptive Intelligence home' })}
            >
              <GiltMark className="k-brand-mark" />
              <span className="k-brand-name">Adaptive Intelligence</span>
            </Link>
            <p className="k-small">
              {t('footer.tag', { defaultValue: 'The brain in silico: simulations you can re-run.' })}
            </p>
          </div>
          <nav className="k-footer-col" aria-label={t('footer.system', { defaultValue: 'The system' })}>
            <h2 className="k-footer-h">{t('footer.system', { defaultValue: 'The system' })}</h2>
            <Link to="/adaptive-intelligence/emulator" className="k-link">
              {t('nav.emulator', { defaultValue: 'Emulator' })}
            </Link>
            <Link to="/adaptive-intelligence/ledger" className="k-link">
              {t('nav.ledger', { defaultValue: 'Ledger' })}
            </Link>
            <Link to="/adaptive-intelligence/compute" className="k-link">
              {t('nav.compute', { defaultValue: 'Compute' })}
            </Link>
            <Link to="/adaptive-intelligence/neuromorphic" className="k-link">
              {t('nav.neuromorphic', { defaultValue: 'Neuromorphic' })}
            </Link>
          </nav>
          <nav className="k-footer-col" aria-label={t('footer.evidence', { defaultValue: 'Evidence' })}>
            <h2 className="k-footer-h">{t('footer.evidence', { defaultValue: 'Evidence' })}</h2>
            <Link to="/adaptive-intelligence/models" className="k-link">
              {t('nav.models', { defaultValue: 'Models' })}
            </Link>
            <Link to="/adaptive-intelligence/simulations" className="k-link">
              {t('nav.simulations', { defaultValue: 'Simulations' })}
            </Link>
            <Link to="/adaptive-intelligence/method" className="k-link">
              {t('nav.method', { defaultValue: 'Validation' })}
            </Link>
            <Link to="/adaptive-intelligence/open-problems" className="k-link">
              {t('nav.open-problems', { defaultValue: 'Open problems' })}
            </Link>
            <Link to="/adaptive-intelligence/ethics" className="k-link">
              {t('nav.ethics', { defaultValue: 'Ethics' })}
            </Link>
          </nav>
          <nav className="k-footer-col" aria-label={t('footer.company', { defaultValue: 'Company' })}>
            <h2 className="k-footer-h">{t('footer.company', { defaultValue: 'Company' })}</h2>
            <Link to="/adaptive-intelligence/careers" className="k-link">
              {t('nav.careers', { defaultValue: 'Careers' })}
            </Link>
            <Link to="/adaptive-intelligence/contact" className="k-link">
              {t('footer.contact', { defaultValue: 'Contact and access' })}
            </Link>
            <a href={`mailto:${ACCESS_EMAIL}`} className="k-link">
              {ACCESS_EMAIL}
            </a>
            <a href="/deeplink" className="k-link">
              {t('footer.deeplink', { defaultValue: 'Sister venture: RMH Deeplink' })}
            </a>
          </nav>
        </div>
        <div className="k-footer-base">
          <a className="k-link k-back" href="/">
            <span aria-hidden="true" className="k-back-arrow">
              ←
            </span>{' '}
            RMH Studios
          </a>
          <span>{t('copyright', { defaultValue: '© 2026 Adaptive Intelligence' })}</span>
          <span>{t('venture-credit-2', { defaultValue: 'A venture from RMH Studios' })}</span>
        </div>
        <p className="k-small k-footer-note">
          {t('footer.note', {
            defaultValue:
              'Adaptive Intelligence is fictional; cited literature is real. Everything here is computational: models, numerics and software. Nothing on this site is medical, and no simulation described claims to be conscious.',
          })}
        </p>
      </div>
    </footer>
  );
}
