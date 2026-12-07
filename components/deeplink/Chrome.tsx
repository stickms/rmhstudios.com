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

/** The mark: a dot with its error bar, whisker and end caps. */
export function Mark({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 22 30" fill="none" aria-hidden="true" focusable="false">
      <path d="M11 3v24M6 3h10M6 27h10" stroke="currentColor" strokeWidth="2" strokeLinecap="square" />
      <circle className="dl-mark-dot" cx="11" cy="15" r="4.5" />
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

/**
 * What each page looks like today, for the menu's swatches. A page that has not been redesigned yet shows the lapis it
 * still wears; its entry changes in the commit that redesigns it.
 */
const LAPIS: [string, string] = ['#0b1640', '#d9b65c'];
const SWATCH: Record<DeeplinkPage | 'index', [string, string]> = {
  index: ['#efeae0', '#b92d14'],
  'co-scientist': LAPIS,
  capabilities: LAPIS,
  atlas: LAPIS,
  instrument: LAPIS,
  methods: LAPIS,
  'open-problems': LAPIS,
  bibliography: ['#ffffff', '#0b4fd6'],
  glossary: ['#efd8cf', '#8a1c10'],
  ethics: LAPIS,
  charter: ['#4a0f1a', '#f0b35a'],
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
      <nav className="dl-menu-inner" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
        <p className="dl-menu-note">
          {t('nav.menu-note', { defaultValue: 'Every page is a different room. The swatch is its ground and its accent.' })}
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
                  style={{ background: row.swatch[0], '--sw-dot': row.swatch[1] } as CSSProperties}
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

  return (
    <>
      <header className="dl-bar">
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
