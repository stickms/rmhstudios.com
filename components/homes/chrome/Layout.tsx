/**
 * RMHHomes: the site's shell, one scheme on every page (docs/superpowers/specs/2026-12-07-homes-site-scheme.md). A light
 * bar ruled with the mark's lot line, four plain words and a teal "Post a listing"; a menu that is the atlas's index
 * sheet (each page a numbered sheet with its plan glyph); an ink land-registry footer; and the pin drop between pages
 * (the mark's roof lifts and settles on its lot line). Everything between the bar and the footer is a sheet of the atlas
 * (components/homes/homes.css). `children` stands in for the page when the route's error or not-found page renders.
 */
import { Fragment, createContext, useContext, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { Link, Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { motionStill } from '@/lib/appearance/prefs';
import { pageKeyFor, SHEET, SURVEY_GROUND, type HomesPageKey } from '@/lib/homes/pages';
import { Mark } from './Mark';

/** Where "Post a listing" goes: the form, or the sign-in that returns to it. */
function usePostLink() {
  const { data: session } = useSession();
  return session
    ? ({ to: '/homes/submit' } as const)
    : ({ to: '/login', search: { callbackURL: '/homes/submit' } } as const);
}

/** True inside a shell: the not-found and error pages render their own shell, which must not nest in the route's. */
const InShell = createContext(false);

export default function HomesLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InShell);
  if (nested) return <>{children}</>;
  return <Shell>{children}</Shell>;
}

function Shell({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-homes');
  const leaf = useRouterState({ select: (s) => pageKeyFor(s.matches.at(-1)?.routeId) });
  const key: HomesPageKey = children ? 'status' : leaf;

  // The survey ground reaches the overscroll and the notch: `html` takes it, and gives it back on the way out.
  useLayoutEffect(() => {
    const html = document.documentElement;
    const prev = html.style.backgroundColor;
    html.style.backgroundColor = SURVEY_GROUND;
    return () => {
      html.style.backgroundColor = prev;
    };
  }, []);

  // The pin drop: after the first navigation the mark's roof settles on its lot line and the next page fades in.
  const drop = usePinDrop();

  return (
    <InShell.Provider value>
    <div className="hm-root" data-hm-page={key}>
      <a className="hm-skip" href="#main">
        {t('skip', { defaultValue: 'Skip to the page' })}
      </a>
      <Nav drop={drop} />
      <main id="main" className="hm-main" data-routed={drop > 0 ? '' : undefined}>
        {children ?? <Outlet />}
      </main>
      <Footer page={key} />
    </div>
    </InShell.Provider>
  );
}

/* ── the bar ───────────────────────────────────────────────────────────── */

function Nav({ drop }: { drop: number }) {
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
          <Mark key={drop} className={drop > 0 ? 'hm-brand-mark is-drop' : 'hm-brand-mark'} />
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
 * The menu as the atlas's index sheet: one row per sheet, each with its sheet number, the page's name and one line about it,
 * and a plan glyph in ink on survey paper. Focus moves in, the page behind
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
    { to: '/homes/submit', key: 'submit', label: t('menu-submit', { defaultValue: 'Post a listing' }), line: t('menu-submit-line', { defaultValue: 'Paint the sign, add the photos' }), current: pathname === '/homes/submit' },
    { to: '/homes/manage', key: 'manage', label: t('menu-manage', { defaultValue: 'Your homes' }), line: t('menu-manage-line', { defaultValue: 'Your listings, saved homes and alerts' }), current: pathname === '/homes/manage' },
    { to: '/homes/rent-split', key: 'split', label: t('menu-split', { defaultValue: 'Rent split' }), line: t('menu-split-line', { defaultValue: 'A floor plan whose areas are what each room pays' }), current: pathname === '/homes/rent-split' },
  ];

  return (
    <div id="hm-menu" ref={menu} className="hm-menu" hidden={!open} role="dialog" aria-modal="true" aria-label={t('menu-label', { defaultValue: 'All pages of RMHHomes' })}>
      <div className="hm-menu-in">
        <p className="hm-menu-lede">{t('menu-lede-atlas', { defaultValue: 'Every page is one sheet of the atlas.' })}</p>
        <ul className="hm-mrows">
          {rows.map((r) => (
            <Fragment key={r.key}>
            <li>
              <Link {...(r.to === '/homes/submit' ? post : { to: r.to })} className="hm-mrow" aria-current={r.current ? 'page' : undefined}>
                <span className="hm-mrow-n hm-ref" aria-hidden="true">
                  {t('menu-sheet', { defaultValue: 'Sheet {{n}}', n: SHEET[r.key] })}
                </span>
                <span className="hm-mrow-name">{r.label}</span>
                <span className="hm-mrow-line">{r.line}</span>
                <span className={`hm-sw hm-sw-${r.key}`} aria-hidden="true">
                  <u />
                </span>
              </Link>
            </li>
            {r.key === 'index' ? (
              <li>
                {/* Sheet 2 is any listing: reached from a lot, so it is a row without a link. */}
                <div className="hm-mrow hm-mrow-sub">
                  <span className="hm-mrow-n hm-ref" aria-hidden="true">
                    {t('menu-sheet', { defaultValue: 'Sheet {{n}}', n: SHEET.listing })}
                  </span>
                  <span className="hm-mrow-name">{t('menu-listing', { defaultValue: 'Any listing' })}</span>
                  <span className="hm-mrow-line">{t('menu-listing-line', { defaultValue: 'Opened from a lot on the map or a card' })}</span>
                  <span className="hm-sw hm-sw-listing" aria-hidden="true">
                    <u />
                  </span>
                </div>
              </li>
            ) : null}
            </Fragment>
          ))}
        </ul>
        <p className="hm-menu-back">
          <Link to="/" className="hm-textlink">
            {t('back-to-studios', { defaultValue: 'Back to RMH Studios' })} <span aria-hidden="true" className="hm-arw">→</span>
          </Link>
        </p>
        <div className="hm-menu-end" aria-hidden="true">
          <Mark />
          <span className="hm-ref">{t('menu-end', { defaultValue: 'RMH-HOMES / 6 sheets' })}</span>
        </div>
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

/* ── the pin drop ─────────────────────────────────────────────────────── */

/**
 * On navigation between pages the mark's roof in the bar lifts 4px and settles back onto its lot line (220ms) and the
 * new page fades in over 120ms: the one motion of the site. It returns a counter that is 0 until the first navigation.
 * A visitor who stopped ambient motion, or prefers reduced motion, gets an instant cut: the counter stays 0.
 */
function usePinDrop(): number {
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
  }, [pathname]);
  return run;
}
