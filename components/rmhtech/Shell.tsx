/**
 * Adaptive Intelligence: the chrome. A 56px screen bar with the wordmark, ten numbered page labels and the Index button;
 * the Index, a directory of the site's page templates; and the footer colophon. This is the brand thread: everything
 * inside `<main>` belongs to the page, which wraps itself in `AiPage` and names its ground (paper, sheet or screen).
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AI_PAGES, pageFor } from './registry';
import type { AiFigure, AiGround, AiPageId } from './registry';
import { ACCESS_EMAIL } from './shared';
import { useReveal } from './motion/useReveal';
import './shell.css';

/** The wrapper every page renders inside `<main>`: `ground` binds the site's tokens (shell.css): paper, sheet or screen. */
export function AiPage({
  id,
  ground,
  className = '',
  style,
  children,
}: {
  id: string;
  ground: AiGround;
  className?: string;
  style?: CSSProperties;
  children: ReactNode;
}) {
  // Every page's `[data-rise]` blocks arrive once as they come into view (the kit's arrival, kit.css); none under Still.
  const root = useRef<HTMLDivElement>(null);
  useReveal(root);
  return (
    <div
      ref={root}
      className={`ai-page ai-p-${id} ${className}`.trim()}
      data-ai-page={id}
      data-ground={ground}
      style={style}
    >
      {children}
    </div>
  );
}

/** The ten labelled pages, in bar order. Literal `t()` calls so the extractor finds every key. */
function useNav(): { to: string; label: string }[] {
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

/** English names of the templates for the Index; the literal calls keep the extractor honest. */
function useDirectoryNames(): Record<AiPageId, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    index: t('dir.index', { defaultValue: 'Index' }),
    models: t('dir.models', { defaultValue: 'Models' }),
    model: t('dir.model', { defaultValue: 'A model, as a datasheet' }),
    simulations: t('dir.simulations', { defaultValue: 'Simulations' }),
    simulation: t('dir.simulation', { defaultValue: 'A study, as a listing' }),
    emulator: t('dir.emulator', { defaultValue: 'Emulator' }),
    method: t('dir.method', { defaultValue: 'Validation' }),
    ledger: t('dir.ledger', { defaultValue: 'Ledger' }),
    compute: t('dir.compute', { defaultValue: 'Compute' }),
    neuromorphic: t('dir.neuromorphic', { defaultValue: 'Neuromorphic' }),
    ethics: t('dir.ethics', { defaultValue: 'Ethics' }),
    'open-problems': t('dir.open-problems', { defaultValue: 'Open problems' }),
    careers: t('dir.careers', { defaultValue: 'Careers' }),
    contact: t('dir.contact', { defaultValue: 'Contact' }),
  };
}

/** What each page is, in the instrument's vocabulary; literal calls keep the extractor honest. */
function useFigureNames(): Record<AiFigure, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    plate: t('dir.figure.plate', { defaultValue: 'plate' }),
    rack: t('dir.figure.rack', { defaultValue: 'rack' }),
    datasheet: t('dir.figure.datasheet', { defaultValue: 'datasheet' }),
    listing: t('dir.figure.listing', { defaultValue: 'listing' }),
    recorder: t('dir.figure.recorder', { defaultValue: 'recorder' }),
    verdict: t('dir.figure.verdict', { defaultValue: 'verdict' }),
    register: t('dir.figure.register', { defaultValue: 'register' }),
    nomogram: t('dir.figure.nomogram', { defaultValue: 'nomogram' }),
    floorplan: t('dir.figure.floorplan', { defaultValue: 'floorplan' }),
    statements: t('dir.figure.statements', { defaultValue: 'statements' }),
    problems: t('dir.figure.problems', { defaultValue: 'problem set' }),
    arbor: t('dir.figure.arbor', { defaultValue: 'arbor' }),
    slip: t('dir.figure.slip', { defaultValue: 'call slip' }),
  };
}

/* ── the Index (menu) ────────────────────────────────────────────────────── */

function IndexMenu({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rmhtech');
  const names = useDirectoryNames();
  const figures = useFigureNames();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const here = pageFor(pathname)?.page.id;
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves in, the page behind is inert, Tab stays inside, Escape closes and focus returns to the button.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.tmc-root main, .tmc-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    // The bar's Close button is part of the loop: it sits above the menu, so a pointer or a Tab can reach it.
    const focusables = () =>
      [
        ...Array.from(menu.current?.querySelectorAll<HTMLElement>('a[href], button') ?? []),
        ...(toggleRef.current ? [toggleRef.current] : []),
      ].filter((el) => !el.hidden);
    (menu.current?.querySelector<HTMLElement>('[aria-current="page"]') ?? focusables()[0])?.focus();
    const toggle = toggleRef.current;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      if (e.key !== 'Tab') return;
      const list = focusables();
      const first = list[0];
      const last = list[list.length - 1];
      if (!first || !last) return;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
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
    <div id="ai-index" ref={menu} className="ai-index" hidden={!open}>
      <nav className="ai-index-in" aria-label={t('nav.index-label', { defaultValue: 'Index of pages' })}>
        <p className="ai-index-lede">
          {t('dir.lede-4', {
            defaultValue: 'Fourteen pages, on a light ground or on the black keynote stage.',
          })}
        </p>
        <ol className="ai-index-list">
          {AI_PAGES.map((p, i) => (
            <li key={p.id}>
              <Link
                to={p.to}
                className="ai-index-row"
                aria-current={here === p.id ? 'page' : undefined}
                onClick={onClose}
              >
                <span className="ai-index-no">{String(i + 1).padStart(2, '0')}</span>
                <span className="ai-index-name">{names[p.id]}</span>
                <span className="ai-index-figure">{figures[p.figure]}</span>
                <span className="ai-index-sw" data-ground={p.ground} aria-hidden="true" />
                <span className="ai-index-state">
                  {here === p.id ? t('dir.here', { defaultValue: 'You are here' }) : ''}
                </span>
              </Link>
            </li>
          ))}
        </ol>
        <Link to="/adaptive-intelligence/contact" className="ai-index-cta" onClick={onClose}>
          {t('request-access', { defaultValue: 'Request access' })}
        </Link>
      </nav>
    </div>
  );
}

/* ── the bar ─────────────────────────────────────────────────────────────── */

export function Bar() {
  const { t } = useTranslation('c-rmhtech');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const nav = useNav();
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useEffect(() => setOpen(false), [pathname]);

  return (
    <>
      <header className="ai-bar" data-open={open || undefined}>
        <div className="ai-bar-in">
          <Link
            className="ai-brand"
            to="/adaptive-intelligence"
            aria-label={t('ai-home', { defaultValue: 'Adaptive Intelligence home' })}
          >
            <img
              className="ai-brand-mark"
              src="/brand/adaptive-intelligence-mark.svg"
              alt=""
              width={28}
              height={28}
              suppressHydrationWarning
            />
            <span className="ai-brand-name">Adaptive Intelligence</span>
          </Link>
          <nav className="ai-bar-nav" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {nav.map((item, i) => (
              <Link key={item.to} to={item.to} className="ai-bar-link" aria-current={isCurrent(pathname, item.to)}>
                <span className="ai-bar-no" aria-hidden="true">
                  {String(i + 1).padStart(2, '0')}
                </span>{' '}
                {item.label}
              </Link>
            ))}
          </nav>
          {/* ui-handrolled-ok: the bar's Index control is drawn in the chrome's fixed ink, not the site tokens */}
          <button
            ref={toggle}
            type="button"
            className="ai-bar-btn"
            aria-expanded={open}
            aria-controls="ai-index"
            onClick={() => setOpen((o) => !o)}
          >
            {open ? t('nav.close', { defaultValue: 'Close' }) : t('nav.index', { defaultValue: 'Index' })}
          </button>
        </div>
        <div className="ai-bar-rule" aria-hidden="true">
          {/* Remounted per path, so the pulse runs once on every navigation (shell.css, the bar rule). */}
          <span key={pathname} className="ai-bar-pulse" />
        </div>
      </header>
      <IndexMenu open={open} onClose={close} toggleRef={toggle} />
    </>
  );
}

/* ── footer ──────────────────────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rmhtech');
  const nav = useNav();
  const label = (to: string) => nav.find((n) => n.to === to)!.label;
  const link = (to: string, text?: string) => (
    <Link to={to} className="ai-foot-link">
      {text ?? label(to)}
    </Link>
  );
  return (
    <footer className="ai-foot">
      <div className="ai-foot-in">
        <div className="ai-foot-cols">
          <div>
            <p className="ai-foot-name">Adaptive Intelligence</p>
            <p className="ai-foot-tag">
              {t('footer.tag', { defaultValue: 'The brain in silico: simulations you can re-run.' })}
            </p>
          </div>
          <nav aria-label={t('footer.system', { defaultValue: 'The system' })}>
            <h2 className="ai-foot-h">{t('footer.system', { defaultValue: 'The system' })}</h2>
            {link('/adaptive-intelligence/emulator')}
            {link('/adaptive-intelligence/ledger')}
            {link('/adaptive-intelligence/compute')}
            {link('/adaptive-intelligence/neuromorphic')}
          </nav>
          <nav aria-label={t('footer.evidence', { defaultValue: 'Evidence' })}>
            <h2 className="ai-foot-h">{t('footer.evidence', { defaultValue: 'Evidence' })}</h2>
            {link('/adaptive-intelligence/models')}
            {link('/adaptive-intelligence/simulations')}
            {link('/adaptive-intelligence/method')}
            {link('/adaptive-intelligence/open-problems')}
            {link('/adaptive-intelligence/ethics')}
          </nav>
          <nav aria-label={t('footer.company', { defaultValue: 'Company' })}>
            <h2 className="ai-foot-h">{t('footer.company', { defaultValue: 'Company' })}</h2>
            {link('/adaptive-intelligence/careers')}
            {link('/adaptive-intelligence/contact', t('footer.contact', { defaultValue: 'Contact and access' }))}
            <a href={`mailto:${ACCESS_EMAIL}`} className="ai-foot-link">
              {ACCESS_EMAIL}
            </a>
            <a href="/deeplink" className="ai-foot-link">
              {t('footer.deeplink', { defaultValue: 'Sister venture: RMH Deeplink' })}
            </a>
          </nav>
        </div>
        <p className="ai-foot-memorial">
          {t('footer.memorial', { defaultValue: 'In memory of Steve Jobs, 1955–2011.' })}
        </p>
        <p className="ai-foot-set">
          {t('footer.set-4', {
            defaultValue:
              'Set in Inter and DM Mono. Photographs of Steve Jobs are used with the consent of his estate, under each photographer’s licence or permission, and credited to them.',
          })}
        </p>
        <div className="ai-foot-base">
          <a className="ai-foot-link" href="/">
            <span aria-hidden="true" className="ai-foot-arrow">
              ←
            </span>{' '}
            RMH Studios
          </a>
          <span>{t('copyright', { defaultValue: '© 2026 Adaptive Intelligence' })}</span>
          <span>{t('venture-credit-2', { defaultValue: 'A venture from RMH Studios' })}</span>
        </div>
        <p className="ai-foot-note">
          {t('footer.note-v2', {
            defaultValue:
              'Everything here is computational (models, numerics and software). Nothing on this site is medical, and no simulation described claims to be conscious.',
          })}
        </p>
      </div>
    </footer>
  );
}
