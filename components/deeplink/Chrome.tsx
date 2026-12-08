/**
 * RMH Deeplink's chrome: the error-bar mark, the bar, the menu (the site's contact sheet) and the footer. Fixed colours
 * that no page overrides (`deeplink.css`); the page lends the bar only its accent, as the rule under it. Everything
 * renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { DeeplinkPage } from '@/lib/deeplink/site';
import { DlLink } from './shared';
import type { DlTo } from './shared';

/** The mark: the astrolabe's mater (a ring with 24 ticks, every sixth long) crossed by the error bar, with its dot. */
export function Mark({ className }: { className?: string }) {
  const ticks = Array.from({ length: 24 }, (_, i) => {
    const a = (i / 24) * Math.PI * 2;
    const r1 = i % 6 === 0 ? 10 : 11.5;
    return `M${(14 + Math.sin(a) * 13).toFixed(2)} ${(14 - Math.cos(a) * 13).toFixed(2)}L${(14 + Math.sin(a) * r1).toFixed(2)} ${(14 - Math.cos(a) * r1).toFixed(2)}`;
  }).join('');
  return (
    <svg className={className} viewBox="0 0 28 28" fill="none" aria-hidden="true" focusable="false">
      <circle cx="14" cy="14" r="9" stroke="currentColor" strokeWidth="1.2" />
      <path d={ticks} stroke="currentColor" strokeWidth="1" />
      <path d="M14 1.5v25M9.5 1.5h9M9.5 26.5h9" stroke="currentColor" strokeWidth="1.8" strokeLinecap="square" />
      <circle className="dl-mark-dot" cx="14" cy="14" r="3.2" />
    </svg>
  );
}

interface NavItem {
  to: DlTo;
  label: string;
  /** In the bar as well as the menu. */
  primary: boolean;
  /** The page's ground and its accent dot, for the menu's swatch. */
  swatch: [string, string];
}

/** The object material of each page and its pigment dot, for the menu's chips (decoration, aria-hidden). */
const VELLUM = '#f1e6c8';
const SWATCH: Record<DeeplinkPage | 'index', [string, string]> = {
  index: [VELLUM, '#b3263a'],
  'co-scientist': [VELLUM, '#ffb35c'],
  capabilities: ['#c9a04a', '#ff9a9a'],
  atlas: ['transparent', '#9cc0ff'],
  instrument: ['#08101f', '#6fd3c8'],
  methods: ['#e5d5aa', '#8fdc8a'],
  'open-problems': [VELLUM, '#ff9d7a'],
  bibliography: ['transparent', '#d0a8ff'],
  glossary: [VELLUM, '#ff9fc0'],
  ethics: [VELLUM, '#9cc0ff'],
  charter: [VELLUM, '#b3263a'],
};

function useNav(): NavItem[] {
  const { t } = useTranslation('c-deeplink');
  return [
    { to: '/deeplink/co-scientist', label: t('nav.co-scientist', { defaultValue: 'The co-scientist' }), primary: true, swatch: SWATCH['co-scientist'] },
    { to: '/deeplink/capabilities', label: t('nav.capabilities', { defaultValue: 'Capabilities' }), primary: true, swatch: SWATCH.capabilities },
    { to: '/deeplink/atlas', label: t('nav.atlas', { defaultValue: 'Atlas' }), primary: true, swatch: SWATCH.atlas },
    { to: '/deeplink/instrument', label: t('nav.instrument', { defaultValue: 'Instrument' }), primary: true, swatch: SWATCH.instrument },
    { to: '/deeplink/methods', label: t('nav.methods', { defaultValue: 'Methods' }), primary: true, swatch: SWATCH.methods },
    { to: '/deeplink/open-problems', label: t('nav.open-problems', { defaultValue: 'Open problems' }), primary: false, swatch: SWATCH['open-problems'] },
    { to: '/deeplink/bibliography', label: t('nav.bibliography', { defaultValue: 'Bibliography' }), primary: false, swatch: SWATCH.bibliography },
    { to: '/deeplink/glossary', label: t('nav.glossary', { defaultValue: 'Glossary' }), primary: false, swatch: SWATCH.glossary },
    { to: '/deeplink/ethics', label: t('nav.ethics', { defaultValue: 'Ethics and neuro-rights' }), primary: false, swatch: SWATCH.ethics },
    { to: '/deeplink/charter', label: t('nav.charter', { defaultValue: 'Charter' }), primary: false, swatch: SWATCH.charter },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

function Menu({ open, onClose, toggleRef }: { open: boolean; onClose: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-deeplink');
  const items = useNav();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves into the menu, the page behind it is inert, and focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.dl-root main, .dl-root footer'));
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

  const rows: { to: DlTo; label: string; swatch: [string, string] }[] = [
    { to: '/deeplink', label: t('nav.home-index', { defaultValue: 'Front page' }), swatch: SWATCH.index },
    ...items,
  ];
  return (
    <div id="dl-menu" ref={menu} className="dl-menu" hidden={!open}>
      <span className="dl-menu-astro dl-orn dl-orn-astrolabe" aria-hidden="true" />
      <nav className="dl-menu-inner" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
        <p className="dl-menu-note">
          {t('nav.menu-note-lapis', { defaultValue: 'Every page is a leaf from one cabinet. The chip shows its material and its pigment.' })}
        </p>
        <ol className="dl-menu-list">
          {rows.map((row, i) => (
            <li key={row.to}>
              <DlLink
                to={row.to}
                className="dl-menu-row"
                aria-current={row.to === '/deeplink' ? (pathname === '/deeplink' ? 'page' : undefined) : isCurrent(pathname, row.to)}
                onClick={onClose}
              >
                <span className="dl-menu-num">{String(i + 1).padStart(2, '0')}</span>
                <span className="dl-menu-name">{row.label}</span>
                <span
                  className="dl-menu-swatch"
                  aria-hidden="true"
                  style={{ '--sw-obj': row.swatch[0], '--sw-dot': row.swatch[1] } as CSSProperties}
                />
              </DlLink>
            </li>
          ))}
        </ol>
        <a href="/" className="dl-menu-back" onClick={onClose}>
          {t('nav.back', { defaultValue: '← RMH Studios' })}
        </a>
      </nav>
    </div>
  );
}

/** The bar: 56px, constant colours, the page's accent as the rule under it. */
export function Nav() {
  const { t } = useTranslation('c-deeplink');
  const items = useNav().filter((i) => i.primary);
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useEffect(() => setOpen(false), [pathname]);
  const [solid, setSolid] = useState(false);
  useEffect(() => {
    const on = () => setSolid(window.scrollY > 24);
    on();
    window.addEventListener('scroll', on, { passive: true });
    return () => window.removeEventListener('scroll', on);
  }, []);

  return (
    <>
      <header className="dl-bar" data-solid={solid ? 'true' : undefined} data-open={open ? 'true' : undefined}>
        <div className="dl-bar-inner">
          <DlLink to="/deeplink" className="dl-brand" aria-label={t('nav.brand-home', { defaultValue: 'RMH Deeplink, front page' })}>
            <Mark className="dl-mark" />
            <span>
              <span className="dl-brand-rmh">{t('brand.rmh', { defaultValue: 'RMH' })}</span>
              <span className="dl-brand-name">{t('brand.deeplink', { defaultValue: 'Deeplink' })}</span>
            </span>
          </DlLink>
          <nav className="dl-bar-links" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <DlLink key={item.to} to={item.to} className="dl-bar-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </DlLink>
            ))}
          </nav>
          <button
            ref={toggle}
            type="button"
            className="dl-bar-toggle"
            aria-expanded={open}
            aria-controls="dl-menu"
            onClick={() => setOpen((o) => !o)}
          >
            {open ? t('nav.close', { defaultValue: 'Close' }) : t('nav.open', { defaultValue: 'Index' })}
          </button>
        </div>
      </header>
      <Menu open={open} onClose={close} toggleRef={toggle} />
    </>
  );
}

export function Footer() {
  const { t } = useTranslation('c-deeplink');
  const items = useNav();
  const work = items.slice(0, 5);
  const record = items.slice(5);
  return (
    <footer className="dl-footer">
      <div className="dl-footer-inner">
        <div className="dl-footer-motto">
          <Mark className="dl-footer-mark" />
          <p className="dl-footer-line">{t('footer.line', { defaultValue: 'The future is neural. The error bars are ours.' })}</p>
          <p className="dl-footer-note">
            {t('footer.fiction', {
              defaultValue:
                'RMH Deeplink is fictional: a co-scientist that does not exist, described as a research programme. The literature it cites is real; check every reference against the original.',
            })}
          </p>
        </div>
        <nav className="dl-footer-cols" aria-label={t('footer.nav-label', { defaultValue: 'All pages' })}>
          <div>
            <p className="dl-footer-head">{t('footer.work', { defaultValue: 'The work' })}</p>
            {work.map((item) => (
              <DlLink key={item.to} to={item.to}>
                {item.label}
              </DlLink>
            ))}
          </div>
          <div>
            <p className="dl-footer-head">{t('footer.record', { defaultValue: 'The record' })}</p>
            {record.map((item) => (
              <DlLink key={item.to} to={item.to}>
                {item.label}
              </DlLink>
            ))}
          </div>
          <div>
            <p className="dl-footer-head">{t('footer.elsewhere', { defaultValue: 'Elsewhere' })}</p>
            <DlLink to="/deeplink">{t('footer.front', { defaultValue: 'Front page' })}</DlLink>
            <a href="/">{t('nav.back', { defaultValue: '← RMH Studios' })}</a>
          </div>
        </nav>
      </div>
      <div className="dl-footer-rule" aria-hidden="true" />
      <div className="dl-footer-bottom">
        <span>{t('footer.copyright', { defaultValue: '© 2026 RMH Deeplink. An RMH Studios venture.' })}</span>
        <span>{t('footer.no-medical', { defaultValue: 'Nothing on this site is medical advice.' })}</span>
      </div>
    </footer>
  );
}
