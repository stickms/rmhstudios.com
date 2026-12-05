/**
 * RMH PMC — shared furniture for the dark, full-bleed system (rmh-pmc.css).
 *
 * `Nav` (transparent over the hero, solid after 80px, hides on scroll down) with
 * its `MenuOverlay`, `Footer`, `PageWipe` (450ms black wipe on route change),
 * `Cta`, `SectionRule` and `PageHero`. The motion primitives live in `./motion`.
 *
 * Everything here renders complete in server HTML; scripts only add behaviour.
 */
import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { ArrowRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cssVars } from '@/components/shared/scroll-scene';
import { RedactReveal } from './motion/RedactReveal';
import { BackgroundVideo } from './motion/BackgroundVideo';
import type { PmcMediaId } from './media';
import { UMBRELLA_IDS, UMBRELLA_NAMES } from './capabilities';

export { cssVars };

/** The company line, in the order the footer and hero set it. */
export const COMPANY_LINE = 'Peace through lethality. Order through strength. RMH PMC.';

/**
 * Routes under /rmh-pmc/* arrive with the later tasks, so the generated route
 * tree does not know them all yet. One cast, here, instead of one per link.
 */
export type PmcTo = string;
const asTo = (to: PmcTo) => to as '/rmh-pmc';

/** The five capability umbrellas, in brief order: derived from capabilities.ts, the one list. */
export const UMBRELLAS = UMBRELLA_IDS.map((id) => ({ id, key: UMBRELLA_NAMES[id].key, label: UMBRELLA_NAMES[id].name }));

function useNavItems() {
  const { t } = useTranslation('c-rmh-pmc');
  return [
    { to: '/rmh-pmc/capabilities', label: t('nav-capabilities', { defaultValue: 'Capabilities' }) },
    { to: '/rmh-pmc/operations', label: t('nav-operations', { defaultValue: 'Operations' }) },
    { to: '/rmh-pmc/newsroom', label: t('nav-newsroom', { defaultValue: 'Newsroom' }) },
    { to: '/rmh-pmc/careers', label: t('nav-careers', { defaultValue: 'Careers' }) },
    { to: '/rmh-pmc/command', label: t('nav-command', { defaultValue: 'Command' }) },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/* ── controls ────────────────────────────────────────────────────────────── */

/** `ink` is the one filled button per view; `line` is the outline one. */
export function Cta({
  to,
  children,
  variant = 'ink',
  search,
  onClick,
}: {
  to: PmcTo;
  children: ReactNode;
  variant?: 'ink' | 'line';
  search?: Record<string, string>;
  onClick?: () => void;
}) {
  return (
    <Link to={asTo(to)} search={search as never} className={`cta cta-${variant}`} onClick={onClick}>
      {children}
    </Link>
  );
}

/** A 1px rule between sections. */
export function SectionRule({ className = '' }: { className?: string }) {
  return <hr className={`rule ${className}`.trim()} />;
}

/**
 * The opening frame of an interior page: footage, the title in display type and
 * one line under it. `redact` sets the title under the redaction bars.
 */
export function PageHero({
  media,
  title,
  line,
  redact = false,
}: {
  media: PmcMediaId;
  title: string;
  line?: ReactNode;
  redact?: boolean;
}) {
  return (
    <section className="phero" data-cursor="video">
      <BackgroundVideo media={media} priority dim={0.55} />
      <div className="phero-inner wrap">
        {redact ? <RedactReveal as="h1" className="t-display" text={title} /> : <h1 className="t-display">{title}</h1>}
        {line ? <p className="t-lede">{line}</p> : null}
      </div>
    </section>
  );
}

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * A black panel that plays once per route change (450ms; 120ms fade under
 * reduced motion, in CSS). Nothing renders on first load, so server HTML and a
 * no-JS visit are never covered; it removes itself when the animation ends and
 * again on a timer, so it can never get stuck.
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
    const timer = window.setTimeout(() => setKey(0), 700);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return <div key={key} className="rmhp-wipe" aria-hidden="true" onAnimationEnd={() => setKey(0)} />;
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

export function MenuOverlay({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation('c-rmh-pmc');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });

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
    <div id="pmc-menu" className="menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <nav className="menu-inner wrap" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
        {items.map((item) => (
          <Link key={item.to} to={asTo(item.to)} className="t-display menu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
            {item.label}
          </Link>
        ))}
        <Link to={asTo('/rmh-pmc/contact')} className="t-heading menu-link menu-contact" onClick={onClose}>
          {t('request-briefing', { defaultValue: 'Request a briefing' })}
        </Link>
      </nav>
    </div>
  );
}

/** Transparent over the hero, solid `--p-black` after 80px; hides on scroll down, returns on scroll up. */
export function Nav() {
  const { t } = useTranslation('c-rmh-pmc');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [solid, setSolid] = useState(false);
  const [hidden, setHidden] = useState(false);
  const [open, setOpen] = useState(false);
  const lastY = useRef(0);

  useEffect(() => {
    lastY.current = window.scrollY;
    const onScroll = () => {
      const y = window.scrollY;
      setSolid(y > 80);
      if (y > lastY.current + 4 && y > 160) setHidden(true);
      else if (y < lastY.current - 4) setHidden(false);
      lastY.current = y;
    };
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  // A route change closes the menu and brings the bar back.
  useEffect(() => {
    setOpen(false);
    setHidden(false);
  }, [pathname]);

  return (
    <>
      <header className="nav" data-solid={solid || open ? 'true' : 'false'} data-hidden={hidden && !open ? 'true' : 'false'}>
        <div className="nav-inner">
          <Link className="nav-brand t-heading" to={asTo('/rmh-pmc')} aria-label={t('rmh-pmc-home', { defaultValue: 'RMH PMC home' })}>
            {t('brand-name', { defaultValue: 'RMH PMC' })}
          </Link>
          <nav className="nav-links" aria-label={t('nav-primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <Link key={item.to} to={asTo(item.to)} className="link-draw" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="nav-right">
            <Link className="cta cta-line nav-cta" to={asTo('/rmh-pmc/contact')}>
              {t('request-briefing', { defaultValue: 'Request a briefing' })}
            </Link>
            <button
              type="button"
              className="nav-toggle"
              aria-expanded={open}
              aria-controls="pmc-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('close-menu', { defaultValue: 'Close' }) : t('open-menu', { defaultValue: 'Menu' })}
            </button>
          </div>
        </div>
      </header>
      <MenuOverlay open={open} onClose={() => setOpen(false)} />
    </>
  );
}

/* ── footer ──────────────────────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <footer className="footer">
      <div className="wrap">
        <p className="t-display footer-line">
          {t('company-line', { defaultValue: COMPANY_LINE })}
        </p>
        <div className="footer-cols">
          <div className="footer-col">
            <h2 className="t-small footer-h">{t('footer-capabilities-heading', { defaultValue: 'Capabilities' })}</h2>
            {UMBRELLAS.map((u) => (
              <Link key={u.id} to={asTo(`/rmh-pmc/capabilities/${u.id}`)} className="link-draw">
                {t(u.key, { defaultValue: u.label })}
              </Link>
            ))}
          </div>
          <div className="footer-col">
            <h2 className="t-small footer-h">{t('footer-company-heading', { defaultValue: 'Company' })}</h2>
            <Link to={asTo('/rmh-pmc/operations')} className="link-draw">{t('footer-operations', { defaultValue: 'Operations' })}</Link>
            <Link to={asTo('/rmh-pmc/newsroom')} className="link-draw">{t('footer-newsroom', { defaultValue: 'Newsroom' })}</Link>
            <Link to={asTo('/rmh-pmc/careers')} className="link-draw">{t('footer-careers', { defaultValue: 'Careers' })}</Link>
            <Link to={asTo('/rmh-pmc/command')} className="link-draw">{t('footer-command', { defaultValue: 'Command' })}</Link>
            <Link to={asTo('/rmh-pmc/contact')} className="link-draw">{t('footer-contact', { defaultValue: 'Contact' })}</Link>
          </div>
        </div>
        <div className="footer-bottom">
          <span className="t-small">{t('copyright', { defaultValue: '© 2026 RMH PMC LLC · An RMH Studios company' })}</span>
          <span className="t-small">{t('footer-fiction', { defaultValue: 'RMH PMC is a work of fiction.' })}</span>
        </div>
      </div>
    </footer>
  );
}

/* ── deprecated: the old pages' helpers ──────────────────────────────────── */

/** @deprecated removed when pages are rewritten (Tasks 2-6) */
export function Arrow({ className = 'arw' }: { className?: string }) {
  return <ArrowRight className={className} aria-hidden="true" strokeWidth={1.8} />;
}

/** @deprecated removed when pages are rewritten (Tasks 2-6) */
export function Words({ text, start = 0, steel }: { text: string; start?: number; steel?: number[] }) {
  void start;
  void steel;
  return <>{text}</>;
}

/** @deprecated removed when pages are rewritten (Tasks 2-6) */
export function MetaLine({ fields }: { fields: [ReactNode, string][] }) {
  return (
    <div className="t-small">
      {fields.map(([label, value], i) => (
        <span key={i}>
          {label} {value}{' '}
        </span>
      ))}
    </div>
  );
}

/** @deprecated removed when pages are rewritten (Tasks 2-6) */
export function SecHead({ desig, title, lede, className = '' }: { desig: ReactNode; title: ReactNode; lede?: ReactNode; className?: string }) {
  return (
    <header className={className || undefined}>
      <span className="t-small">{desig}</span>
      <h2 className="t-heading">{title}</h2>
      {lede ? <p className="t-body">{lede}</p> : null}
    </header>
  );
}

/** @deprecated removed when pages are rewritten (Tasks 2-6) */
export function PageHead({
  title,
  lede,
  children,
}: {
  meta?: [ReactNode, string][];
  desig?: ReactNode;
  title: string;
  lede?: ReactNode;
  seed?: number;
  children?: ReactNode;
}) {
  return (
    <section className="phero">
      <div className="phero-inner wrap">
        <h1 className="t-display">{title}</h1>
        {lede ? <p className="t-lede">{lede}</p> : null}
        {children}
      </div>
    </section>
  );
}

/** @deprecated removed when pages are rewritten (Tasks 2-6) */
export function CtaBand({ title, body, children }: { desig?: ReactNode; title: ReactNode; body?: ReactNode; children: ReactNode }) {
  return (
    <section className="wrap sec">
      <h2 className="t-section">{title}</h2>
      {body ? <p className="t-body">{body}</p> : null}
      <div>{children}</div>
    </section>
  );
}
