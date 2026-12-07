/**
 * RMHHomes: the site's shell. A graphite bar with the roof-and-lot-line mark, four plain words and a brass
 * "Post a listing"; a menu that is the site's contact sheet (one swatch per page, each in its own ground); a land-registry
 * footer; and the lot-line wipe between pages. Everything between the bar and the footer belongs to the page, which
 * draws its own ground (`.hm-p-*`, components/homes/homes.css). `children` stands in for the page when the route's
 * error or not-found page renders.
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { Link, Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { motionStill } from '@/lib/appearance/prefs';
import { PAGE_ACCENT, PAGE_BG, pageKeyFor, type HomesPageKey } from '@/lib/homes/pages';
import { Mark } from './Mark';

/** Where "Post a listing" goes: the form, or the sign-in that returns to it. */
function usePostLink() {
  const { data: session } = useSession();
  return session
    ? ({ to: '/homes/submit' } as const)
    : ({ to: '/login', search: { callbackURL: '/homes/submit' } } as const);
}

/** The sheet numbers of the menu: the registry stamp in the footer names the page the visitor is on. */
const SHEET: Record<HomesPageKey, number> = { index: 1, listing: 2, compare: 3, submit: 4, manage: 5, split: 6, status: 0 };

export default function HomesLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-homes');
  const leaf = useRouterState({ select: (s) => pageKeyFor(s.matches.at(-1)?.routeId) });
  const key: HomesPageKey = children ? 'status' : leaf;

  // The page's ground reaches the overscroll and the notch: `html` takes it, and gives it back on the way out.
  useLayoutEffect(() => {
    const html = document.documentElement;
    const prev = html.style.backgroundColor;
    html.style.backgroundColor = PAGE_BG[key];
    return () => {
      html.style.backgroundColor = prev;
    };
  }, [key]);

  return (
    <div className="hm-root" data-hm-page={key}>
      <a className="hm-skip" href="#main">
        {t('skip', { defaultValue: 'Skip to the page' })}
      </a>
      <Nav />
      <main id="main" className="hm-main">
        {children ?? <Outlet />}
      </main>
      <Footer page={key} />
      <LotLineWipe page={key} />
    </div>
  );
}

/* ── the bar ───────────────────────────────────────────────────────────── */

function Nav() {
  const { t } = useTranslation('c-homes');
  const post = usePostLink();
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  const links = [
    { to: '/homes', label: t('nav-browse', { defaultValue: 'Browse' }), exact: true },
    { to: '/homes/compare', label: t('nav-compare', { defaultValue: 'Compare' }), exact: false },
    { to: '/homes/rent-split', label: t('nav-rent-split', { defaultValue: 'Rent split' }), exact: false },
    { to: '/homes/manage', label: t('nav-your-homes', { defaultValue: 'Your homes' }), exact: false },
  ] as const;
  return (
    <header className="hm-nav">
      <div className="hm-nav-in">
        <Link to="/homes" className="hm-brand" aria-label={t('brand-label', { defaultValue: 'RMHHomes, all homes' })}>
          <Mark className="hm-brand-mark" />
          <span className="hm-word" aria-hidden="true">
            <span>RMH</span>
            <b>Homes</b>
          </span>
        </Link>
        <nav className="hm-links" aria-label={t('nav-label', { defaultValue: 'RMHHomes' })}>
          {links.map((l) => (
            <Link key={l.to} to={l.to} className="hm-link" activeOptions={{ exact: l.exact }} activeProps={{ 'aria-current': 'page' }}>
              {l.label}
            </Link>
          ))}
        </nav>
        <Link {...post} className="hm-post">
          <span className="hm-post-long">{t('nav-post', { defaultValue: 'Post a listing' })}</span>
          <span className="hm-post-short" aria-hidden="true">
            {t('nav-post-short', { defaultValue: 'Post' })}
          </span>
        </Link>
        <button
          ref={toggle}
          type="button"
          className="hm-menu-btn"
          aria-expanded={open}
          aria-controls="hm-menu"
          onClick={() => setOpen((v) => !v)}
        >
          {open ? t('menu-close', { defaultValue: 'Close' }) : t('menu-open', { defaultValue: 'Menu' })}
        </button>
      </div>
      <MenuOverlay open={open} onClose={close} toggleRef={toggle} />
    </header>
  );
}

/**
 * The menu as the site's contact sheet: six rows, each with a 40x28 swatch drawn in that page's own ground (its accent
 * as a dot, its signature as three lines), then the page's name and one line about it. Focus moves in, the page behind
 * is inert, Escape closes it and focus returns to the button.
 */
function MenuOverlay({ open, onClose, toggleRef }: { open: boolean; onClose: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-homes');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const post = usePostLink();
  const menu = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.hm-main, .hm-foot'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef.current;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        const rows = Array.from(menu.current?.querySelectorAll<HTMLElement>('.hm-mrow') ?? []);
        const at = rows.indexOf(document.activeElement as HTMLElement);
        if (at < 0) return;
        e.preventDefault();
        const next = rows[(at + (e.key === 'ArrowDown' ? 1 : rows.length - 1)) % rows.length];
        next?.focus();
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

  // Following a link closes the menu.
  useEffect(() => {
    onClose();
  }, [pathname, onClose]);

  const rows: ReadonlyArray<{ to: '/homes' | '/homes/listing/$id' | '/homes/compare' | '/homes/submit' | '/homes/manage' | '/homes/rent-split'; key: HomesPageKey; label: string; line: string; current: boolean }> = [
    { to: '/homes', key: 'index', label: t('menu-index', { defaultValue: 'Browse' }), line: t('menu-index-line', { defaultValue: 'A map of every home posted by members' }), current: pathname === '/homes' || pathname === '/homes/' },
    { to: '/homes/compare', key: 'compare', label: t('menu-compare', { defaultValue: 'Compare' }), line: t('menu-compare-line', { defaultValue: 'Saved homes side by side, one ruler per row' }), current: pathname === '/homes/compare' },
    { to: '/homes/rent-split', key: 'split', label: t('menu-split', { defaultValue: 'Rent split' }), line: t('menu-split-line', { defaultValue: 'A floor plan whose areas are what each room pays' }), current: pathname === '/homes/rent-split' },
    { to: '/homes/manage', key: 'manage', label: t('menu-manage', { defaultValue: 'Your homes' }), line: t('menu-manage-line', { defaultValue: 'Your listings, saved homes and alerts' }), current: pathname === '/homes/manage' },
    { to: '/homes/submit', key: 'submit', label: t('menu-submit', { defaultValue: 'Post a listing' }), line: t('menu-submit-line', { defaultValue: 'Paint the sign, add the photos' }), current: pathname === '/homes/submit' },
  ];

  return (
    <div id="hm-menu" ref={menu} className="hm-menu" hidden={!open} role="dialog" aria-modal="true" aria-label={t('menu-label', { defaultValue: 'All pages of RMHHomes' })}>
      <div className="hm-menu-in">
        <p className="hm-menu-lede">{t('menu-lede', { defaultValue: 'Every page here is a different kind of object.' })}</p>
        <ul className="hm-mrows">
          {rows.map((r, i) => (
            <li key={r.key}>
              <Link {...(r.to === '/homes/submit' ? post : { to: r.to })} className="hm-mrow" aria-current={r.current ? 'page' : undefined}>
                <span className="hm-mrow-n" aria-hidden="true">
                  {String(i + 1).padStart(2, '0')}
                </span>
                <span className="hm-mrow-name">{r.label}</span>
                <span className="hm-mrow-line">{r.line}</span>
                <span className={`hm-sw hm-sw-${r.key}`} aria-hidden="true">
                  <i />
                  <u />
                </span>
              </Link>
            </li>
          ))}
        </ul>
        <p className="hm-menu-back">
          <Link to="/" className="hm-textlink">
            {t('back-to-studios', { defaultValue: 'Back to RMH Studios' })} <span aria-hidden="true" className="hm-arw">→</span>
          </Link>
        </p>
      </div>
    </div>
  );
}

/* ── the foot ──────────────────────────────────────────────────────────── */

function Footer({ page }: { page: HomesPageKey }) {
  const { t } = useTranslation('c-homes');
  const post = usePostLink();
  const sheet = SHEET[page];
  return (
    <footer className="hm-foot">
      <div className="hm-foot-rule" aria-hidden="true">
        <Mark />
      </div>
      <div className="hm-foot-in">
        <p className="hm-stamp">
          {sheet > 0
            ? t('stamp', { defaultValue: 'RMH-HOMES / sheet {{n}} of 6', n: sheet })
            : t('stamp-none', { defaultValue: 'RMH-HOMES / no such sheet' })}
        </p>
        <nav className="hm-foot-links" aria-label={t('foot-label', { defaultValue: 'More from RMHHomes' })}>
          <Link {...post}>{t('nav-post', { defaultValue: 'Post a listing' })}</Link>
          <Link to="/homes/manage">{t('nav-your-homes', { defaultValue: 'Your homes' })}</Link>
          <Link to="/homes/rent-split">{t('nav-rent-split', { defaultValue: 'Rent split' })}</Link>
          <Link to="/">RMH Studios</Link>
          <Link to="/privacy">{t('foot-privacy', { defaultValue: 'Privacy' })}</Link>
          <Link to="/terms">{t('foot-terms', { defaultValue: 'Terms' })}</Link>
        </nav>
        <p className="hm-credit">
          {t('osm-credit-pre', { defaultValue: 'Map data ©' })}{' '}
          <a href="https://www.openstreetmap.org/copyright" rel="noreferrer noopener">
            {t('osm-credit', { defaultValue: 'OpenStreetMap contributors' })}
          </a>
        </p>
      </div>
    </footer>
  );
}

/* ── the lot-line wipe ─────────────────────────────────────────────────── */

/**
 * On navigation between pages a 2px line in the destination's accent runs down the viewport in 260ms. It takes
 * itself out on `animationend` and on a 700ms timer. A visitor who stopped ambient motion, or prefers reduced
 * motion, gets an instant cut: nothing is mounted.
 */
function LotLineWipe({ page }: { page: HomesPageKey }) {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const first = useRef(true);
  const [run, setRun] = useState(0);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    setRun((n) => n + 1);
    const id = window.setTimeout(() => setRun(0), 700);
    return () => window.clearTimeout(id);
  }, [pathname]);
  if (run === 0) return null;
  return (
    <span
      key={run}
      className="hm-wipe"
      aria-hidden="true"
      style={{ ['--wipe' as string]: PAGE_ACCENT[page] }}
      onAnimationEnd={() => setRun(0)}
    />
  );
}
