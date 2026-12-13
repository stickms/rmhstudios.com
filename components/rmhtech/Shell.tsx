/**
 * Adaptive Intelligence: the chrome. A floating capsule bar with the logo, a few links and the menu button; the menu, the
 * pages in four groups; and the footer colophon. This is the brand thread: everything
 * inside `<main>` belongs to the page, which wraps itself in `AiPage` and names its ground (paper, sheet or screen).
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Menu, X } from 'lucide-react';
import type { AiGround, AiPageId } from './registry';
import { ACCESS_EMAIL } from './shared';
import { useReveal } from './motion/useReveal';
import { useStill } from './motion/prefers';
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
export function useDirectoryNames(): Record<AiPageId, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    index: t('dir.index', { defaultValue: 'Index' }),
    fly: t('dir.fly', { defaultValue: 'Fly brain' }),
    lab: t('dir.lab', { defaultValue: 'Brain lab' }),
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
    credits: t('dir.credits', { defaultValue: 'Credits' }),
  };
}

/* ── the menu ────────────────────────────────────────────────────────────── */

type MenuGroup = { key: string; title: string; links: { to: string; label: string }[] };

/** The pages in four groups for the menu and the footer. Literal `t()` calls so the extractor finds every key. */
function useMenuGroups(): MenuGroup[] {
  const { t } = useTranslation('c-rmhtech');
  const names = useDirectoryNames();
  const nav = useNav();
  const label = (to: string) => nav.find((n) => n.to === to)?.label ?? to;
  const B = '/adaptive-intelligence';
  return [
    {
      key: 'explore',
      title: t('menu.group.explore', { defaultValue: 'Explore' }),
      links: [
        { to: B, label: t('menu.overview', { defaultValue: 'Overview' }) },
        { to: `${B}/fly`, label: names.fly },
        { to: `${B}/lab`, label: names.lab },
      ],
    },
    {
      key: 'system',
      title: t('footer.system', { defaultValue: 'The system' }),
      links: [`${B}/emulator`, `${B}/models`, `${B}/simulations`, `${B}/compute`, `${B}/neuromorphic`].map((to) => ({
        to,
        label: label(to),
      })),
    },
    {
      key: 'evidence',
      title: t('footer.evidence', { defaultValue: 'Evidence' }),
      links: [`${B}/ledger`, `${B}/method`, `${B}/open-problems`, `${B}/ethics`].map((to) => ({ to, label: label(to) })),
    },
    {
      key: 'company',
      title: t('footer.company', { defaultValue: 'Company' }),
      links: [
        { to: `${B}/careers`, label: label(`${B}/careers`) },
        { to: `${B}/contact`, label: names.contact },
        { to: `${B}/credits`, label: names.credits },
      ],
    },
  ];
}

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
  const groups = useMenuGroups();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const clean = pathname.replace(/\/+$/, '') || '/';
  const current = (to: string) =>
    to === '/adaptive-intelligence' ? (clean === to ? 'page' : undefined) : isCurrent(pathname, to);
  const menu = useRef<HTMLDivElement>(null);
  const still = useStill();
  // The sheet stays shown while it closes, so it can fold back up under the bar (shell.css, the menu's motion): 'open'
  // on the way down, 'closing' for 300ms on the way up, then hidden. Under Still it simply appears and goes.
  const [closing, setClosing] = useState(false);
  const wasOpen = useRef(open);
  useEffect(() => {
    if (wasOpen.current && !open && !still) {
      setClosing(true);
      const id = window.setTimeout(() => setClosing(false), 300);
      wasOpen.current = open;
      return () => window.clearTimeout(id);
    }
    wasOpen.current = open;
    setClosing(false);
  }, [open, still]);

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
    // preventScroll: focusing never moves the page under the sheet (a sticky element pulls the scroll toward itself).
    (menu.current?.querySelector<HTMLElement>('[aria-current="page"]') ?? focusables()[0])?.focus({ preventScroll: true });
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
      toggle?.focus({ preventScroll: true });
    };
  }, [open, onClose, toggleRef]);

  // Each heading and row rises in a step after the one before it (shell.css, the menu); `--i` is its place.
  let step = 0;
  const at = () => ({ '--i': step++ }) as CSSProperties;
  return (
    <div
      id="ai-index"
      ref={menu}
      className="ai-index"
      hidden={!open && !closing}
      data-state={open ? 'open' : closing ? 'closing' : 'closed'}
      inert={closing || undefined}
    >
      <nav className="ai-index-in" aria-label={t('nav.index-label', { defaultValue: 'Index of pages' })}>
        <div className="ai-index-groups">
          {groups.map((g) => (
            <section key={g.key} className="ai-index-group" aria-labelledby={`ai-index-h-${g.key}`}>
              <h2 id={`ai-index-h-${g.key}`} className="ai-index-h" style={at()}>
                {g.title}
              </h2>
              <ul className="ai-index-list">
                {g.links.map((l) => (
                  <li key={l.to}>
                    <Link
                      to={l.to}
                      className="ai-index-row"
                      aria-current={current(l.to)}
                      onClick={onClose}
                      style={at()}
                    >
                      <span className="ai-index-dot" aria-hidden="true" />
                      {l.label}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
        <Link to="/adaptive-intelligence/contact" className="ai-index-cta" onClick={onClose} style={at()}>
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
  const names = useDirectoryNames();
  const nav = useNav();
  const label = (to: string) => nav.find((n) => n.to === to)?.label ?? to;
  const B = '/adaptive-intelligence';
  // The wide bar's few links: the two simulators first, then the pages most visitors come for.
  const links = [
    { to: `${B}/fly`, label: names.fly },
    { to: `${B}/lab`, label: names.lab },
    ...[`${B}/models`, `${B}/simulations`, `${B}/emulator`, `${B}/ledger`].map((to) => ({ to, label: label(to) })),
  ];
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
              width={30}
              height={30}
              suppressHydrationWarning
            />
            <span className="ai-brand-name">Adaptive Intelligence</span>
          </Link>
          <nav className="ai-bar-nav" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {links.map((item) => (
              <Link key={item.to} to={item.to} className="ai-bar-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          {/* ui-handrolled-ok: the bar's menu control is drawn in the capsule's own ink, light or dark, not the site tokens */}
          <button
            ref={toggle}
            type="button"
            className="ai-bar-btn"
            aria-expanded={open}
            aria-controls="ai-index"
            aria-label={
              open
                ? t('nav.close-menu', { defaultValue: 'Close menu' })
                : t('nav.open-menu', { defaultValue: 'Open menu' })
            }
            onClick={() => setOpen((o) => !o)}
          >
            {/* Both glyphs are drawn in one cell; the three lines turn into the cross (shell.css, the menu button). */}
            <Menu className="ai-burger-menu" aria-hidden="true" strokeWidth={1.75} />
            <X className="ai-burger-x" aria-hidden="true" strokeWidth={1.75} />
          </button>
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
  const names = useDirectoryNames();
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
          <nav aria-label={t('footer.simulators', { defaultValue: 'Simulators' })}>
            <h2 className="ai-foot-h">{t('footer.simulators', { defaultValue: 'Simulators' })}</h2>
            {link('/adaptive-intelligence/fly', names.fly)}
            {link('/adaptive-intelligence/lab', names.lab)}
          </nav>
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
            {link('/adaptive-intelligence/credits', names.credits)}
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
          {t('footer.set-5', {
            defaultValue:
              'Set in Inter and DM Mono. Photographs of Steve Jobs are used with the consent of his estate. Every picture is credited on the credits page.',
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
