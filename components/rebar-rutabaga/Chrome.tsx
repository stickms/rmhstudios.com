/**
 * Rebar & Rutabaga: the brand thread, and nothing else. The mark (a pearl on a ribbed bar), the wordmark, the slim nav,
 * the menu overlay that is the site's contact sheet, the footer set as a mill certificate and the pearl wipe that
 * crosses between pages. Everything inside `<main>` belongs to the page; this is blackened steel and one candle.
 *
 * Everything renders whole in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { RefObject } from 'react';
import type { ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PAGE_GROUNDS } from '@/lib/rebar-rutabaga/pages';
import type { PageGlyph, PageKey } from '@/lib/rebar-rutabaga/pages';

/** The mark: a 1.5 px bar with diagonal ribs every 6 px, and a pearl resting on it. */
export function Mark({ className = '', pearlX = 30 }: { className?: string; pearlX?: number }) {
  const ribs: string[] = [];
  for (let x = 1; x < 48; x += 6) ribs.push(`M${x} 13.5l3-4`);
  return (
    <svg className={`rrx-mark ${className}`.trim()} viewBox="0 0 48 14" width="48" height="14" aria-hidden="true" focusable="false">
      <path d="M0 11.25H48" fill="none" stroke="currentColor" strokeWidth="1.5" />
      <path d={ribs.join('')} fill="none" stroke="currentColor" strokeWidth="1" opacity=".7" />
      <circle className="rrx-pearl" cx={pearlX} cy="6" r="4.5" fill="var(--rr-candle)" />
    </svg>
  );
}

/** The wordmark: the name in Alegreya with the ampersand in blackletter, in violet. */
export function Wordmark({ className = '' }: { className?: string }) {
  return (
    <span className={`rrx-wordmark ${className}`.trim()}>
      Rebar <span className="rrx-amp">&amp;</span> Rutabaga
    </span>
  );
}


/** The figure of each page, drawn once in ink on a 28px square: a disc, a docket, a bottle, a hook, a plan corner... */
const GLYPHS: Record<PageGlyph, ReactNode> = {
  candle: (
    <>
      <path d="M8 24h12M14 24V13" />
      <path d="M14 4c3 3 3 6 0 8c-3-2-3-5 0-8z" />
    </>
  ),
  disc: (
    <>
      <circle cx="14" cy="14" r="9" />
      <circle cx="14" cy="14" r="3" />
    </>
  ),
  docket: (
    <>
      <path d="M5 6h18" />
      <path d="M8 6v17l3-2l3 2l3-2l3 2V6" />
      <path d="M11 11h6M11 15h6" />
    </>
  ),
  bottle: <path d="M12 3h4v6c3 2 4 4 4 7v8H8v-8c0-3 1-5 4-7z" />,
  hook: (
    <>
      <path d="M14 3v9" />
      <path d="M14 12c-4 0-4 5-2 7c2 2 6 1 6-3" />
      <path d="M5 3h18" />
    </>
  ),
  plan: (
    <>
      <path d="M5 23V5h18" />
      <path d="M5 14h8v9M13 14V9h6" />
    </>
  ),
  setting: (
    <>
      <circle cx="14" cy="14" r="6" />
      <path d="M4 5v18M24 5v18" />
    </>
  ),
  tally: <path d="M6 5v18M11 5v18M16 5v18M21 5v18M4 21L23 7" />,
  arrow: <path d="M4 14h19M16 7l7 7l-7 7" />,
};

function Glyph({ name }: { name: PageGlyph }) {
  return (
    <span className="rrx-glyph" aria-hidden="true">
      <svg viewBox="0 0 28 28" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" strokeLinecap="square">
        {GLYPHS[name]}
      </svg>
    </span>
  );
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rebar-rutabaga') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/** Every page of the house, in the order a guest meets it, each with its name and one line. */
function usePages() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const names: Record<PageKey, [string, string]> = {
    index: [t('site.menu.index', { defaultValue: 'Front of the house' }), t('site.menu.indexLine', { defaultValue: 'Nine spheres in a foundry at nine per cent light.' })],
    menu: [t('site.nav.menu', { defaultValue: 'The menu' }), t('site.menu.menuLine', { defaultValue: 'Nine courses laid on a millimetre plate.' })],
    kitchen: [t('site.nav.kitchen', { defaultValue: 'The kitchen' }), t('site.menu.kitchenLine', { defaultValue: 'Nine cooks, six ways to set a liquid, eleven producers.' })],
    cellar: [t('site.nav.cellar', { defaultValue: 'The cellar' }), t('site.menu.cellarLine', { defaultValue: 'Eight pours, 1,400 bottles at eleven degrees.' })],
    house: [t('site.nav.house', { defaultValue: 'The house' }), t('site.menu.houseLine', { defaultValue: 'Poured in 1963, closed in 1998, lit again in 2021.' })],
    rooms: [t('site.nav.rooms', { defaultValue: 'The rooms' }), t('site.menu.roomsLine', { defaultValue: 'The weighbridge, the hall, the bath, the pattern shop.' })],
    'private-dining': [t('site.nav.private', { defaultValue: 'Private dining' }), t('site.menu.privateLine', { defaultValue: 'The pattern shop for six to ten, the hall on Tuesdays.' })],
    reservations: [t('site.footer.reservations', { defaultValue: 'Reservations' }), t('site.menu.bookLine', { defaultValue: 'Two seatings a night, Wednesday to Saturday.' })],
    visit: [t('site.nav.visit', { defaultValue: 'Visit' }), t('site.menu.visitLine', { defaultValue: 'Verkstadsgatan 4. Doors at quarter past five.' })],
  };
  return PAGE_GROUNDS.map((p) => ({ ...p, name: names[p.key][0], line: names[p.key][1] }));
}

/* ── the pearl wipe ────────────────────────────────────────────────────── */

interface Wipe {
  id: number;
  x: number;
  y: number;
  phase: 'in' | 'out';
}

/**
 * On an internal navigation a circle of steel grows from the pointer (or from the focused
 * link) to cover the viewport in 420 ms, then shrinks to nothing over the new page in 320 ms. It never delays the
 * navigation, it removes itself when its animation ends and again on a timer so it cannot stick, and under reduced
 * motion it is not drawn at all: the page cuts.
 */
export function PearlWipe() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [wipe, setWipe] = useState<Wipe | null>(null);
  const covered = useRef(false);
  const pending = useRef(false);
  const timer = useRef<number>(0);
  const last = useRef(pathname);

  useEffect(() => {
    const onClick = (e: MouseEvent) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
      const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
      if (!a || (a.target && a.target !== '_self') || a.hasAttribute('download')) return;
      const url = new URL(a.href, window.location.href);
      if (url.origin !== window.location.origin || !url.pathname.startsWith('/rebar-rutabaga')) return;
      if (url.pathname.replace(/\/+$/, '') === window.location.pathname.replace(/\/+$/, '')) return;
      const box = a.getBoundingClientRect();
      const keyboard = e.detail === 0;
      covered.current = false;
      pending.current = false;
      setWipe({
        id: Date.now(),
        x: keyboard ? box.left + box.width / 2 : e.clientX,
        y: keyboard ? box.top + box.height / 2 : e.clientY,
        phase: 'in',
      });
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setWipe(null), 1400);
    };
    document.addEventListener('click', onClick, true);
    return () => {
      document.removeEventListener('click', onClick, true);
      window.clearTimeout(timer.current);
    };
  }, []);

  // The new page is in: reveal it as soon as the circle has covered the old one.
  useEffect(() => {
    if (pathname === last.current) return;
    last.current = pathname;
    setWipe((w) => {
      if (!w) return w;
      if (covered.current) return { ...w, phase: 'out' };
      pending.current = true;
      return w;
    });
  }, [pathname]);

  if (!wipe) return null;
  return createPortal(
    <div
      key={`${wipe.id}`}
      className="rrx-wipe"
      data-phase={wipe.phase}
      aria-hidden="true"
      style={{ ['--x' as string]: `${wipe.x}px`, ['--y' as string]: `${wipe.y}px` }}
      onAnimationEnd={(e) => {
        if (e.target !== e.currentTarget) return;
        if (wipe.phase === 'out') {
          setWipe(null);
          return;
        }
        covered.current = true;
        if (pending.current) setWipe((w) => (w ? { ...w, phase: 'out' } : w));
      }}
    />,
    document.body,
  );
}

/* ── nav and menu overlay ──────────────────────────────────────────────── */

function MenuOverlay({ open, onClose, toggleRef }: { open: boolean; onClose: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const pages = usePages();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves in, the page behind goes inert, Escape and Tab stay inside, and focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rr-root main, .rr-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef.current;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      if (e.key !== 'Tab' || !menu.current) return;
      const stops = [toggle, ...Array.from(menu.current.querySelectorAll<HTMLElement>('a'))].filter(Boolean) as HTMLElement[];
      const first = stops[0]!;
      const lastStop = stops[stops.length - 1]!;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        lastStop.focus();
      } else if (!e.shiftKey && document.activeElement === lastStop) {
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
    <div id="rrx-menu" ref={menu} className="rrx-menu" hidden={!open}>
      <nav className="rrx-menu-inner" aria-label={t('site.nav.menuLabel', { defaultValue: 'Site menu' })}>
        <ol className="rrx-menu-list">
          {pages.map((p) => (
            <li key={p.key}>
              <Link to={p.path as '/rebar-rutabaga'} className="rrx-menu-link" aria-current={isCurrent(pathname, p.path)} onClick={onClose}>
                <Glyph name={p.glyph} />
                <span className="rrx-menu-name">{p.name}</span>
                <span className="rrx-menu-line">{p.line}</span>
              </Link>
            </li>
          ))}
        </ol>
      </nav>
    </div>
  );
}

export function Nav() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  useEffect(() => setOpen(false), [pathname]);

  return (
    <>
      <header className="rrx-nav">
        <Link className="rrx-brand" to="/rebar-rutabaga" aria-label={t('site.nav.home', { defaultValue: 'Rebar & Rutabaga, the front page' })}>
          <Mark />
          <Wordmark />
        </Link>
        <div className="rrx-nav-end">
          <Link className="rrx-reserve" to="/rebar-rutabaga/reservations">
            {t('site.nav.reserveShort', { defaultValue: 'Reserve' })}
          </Link>
          <button ref={toggle} type="button" className="rrx-toggle" aria-expanded={open} aria-controls="rrx-menu" onClick={() => setOpen((o) => !o)}>
            {open ? t('site.nav.close', { defaultValue: 'Close' }) : t('site.nav.open', { defaultValue: 'Menu' })}
          </button>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer: a mill certificate ────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const pages = usePages();
  return (
    <footer className="rrx-footer">
      <div className="rrx-cert">
        <div className="rrx-cell rrx-cell-name">
          <Mark />
          <Wordmark />
        </div>
        <address className="rrx-cell rrx-cell-address">
          <span className="rrx-k">{t('site.foot.address', { defaultValue: 'Address' })}</span>
          {t('site.footer.street', { defaultValue: 'Verkstadsgatan 4, 417 07 Göteborg, Sverige' })}
        </address>
        <p className="rrx-cell">
          <span className="rrx-k">{t('site.foot.doors', { defaultValue: 'Doors' })}</span>
          <bdi>17:15 · 20:30</bdi>
          <br />
          {t('site.foot.nights', { defaultValue: 'Wednesday to Saturday' })}
        </p>
        <p className="rrx-cell">
          <span className="rrx-k">{t('site.footer.seatings', { defaultValue: 'Seatings' })}</span>
          <bdi>17:30 · 20:45</bdi>
          <br />
          {t('site.foot.covers', { defaultValue: '22 covers each' })}
        </p>
        <p className="rrx-cell">
          <span className="rrx-k">{t('book.telephone', { defaultValue: 'Telephone' })}</span>
          <a href="tel:+4631181463">
            <bdi>+46 31 18 14 63</bdi>
          </a>
          <br />
          <a href="mailto:bord@rebarochrutabaga.se">bord@rebarochrutabaga.se</a>
        </p>
        <p className="rrx-cell rrx-cell-wide">
          <span className="rrx-k">{t('site.foot.booking', { defaultValue: 'Booking' })}</span>
          {t('book.opens', { defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}
        </p>
        <nav className="rrx-cell rrx-cell-wide rrx-cell-links" aria-label={t('site.footer.pages', { defaultValue: 'The house' })}>
          {pages.map((p) => (
            <Link key={p.key} to={p.path as '/rebar-rutabaga'}>
              {p.name}
            </Link>
          ))}
        </nav>
      </div>
      <div className="rrx-rule">
        <Mark className="rrx-rule-mark" pearlX={42} />
        <span>{t('site.foot.colophon', { defaultValue: 'A kitchen by RMH Studios. Two stars. Nine spheres.' })}</span>
        <a href="/">{t('site.footer.studios', { defaultValue: '← RMH Studios' })}</a>
      </div>
    </footer>
  );
}
