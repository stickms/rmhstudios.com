/**
 * RMH Fashion: the house's own furniture (fashion-house.css). `Nav` with its `MenuOverlay` (pattern pieces on
 * tissue paper), `Footer` (a wash-care label), `RouteStitch` (one stitch drawn across on a route change), and the
 * links every page uses. `Cta` and `PageHero` still serve the pages of a later chunk (rmh-fashion.css).
 *
 * Everything here renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COLLECTION_IDS } from '@/lib/fashion/collection-ids';
import { useCollections } from './copy';
import { Bow, Rocaille } from './ornament';

/** Every path a Fashion link may point at; collection pages resolve to the typed `$id` route. */
export type FashionStaticTo =
  | '/rmh-fashion'
  | '/rmh-fashion/maison'
  | '/rmh-fashion/collections'
  | '/rmh-fashion/atelier'
  | '/rmh-fashion/studio'
  | '/rmh-fashion/lookbook'
  | '/rmh-fashion/appointments';
export type FashionTo = FashionStaticTo | `/rmh-fashion/collections/${string}`;

type FLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
  to: FashionTo;
  /** `?look=` for the studio. */
  look?: string;
  /** The `#look-id` fragment on a collection page. */
  hash?: string;
};

/** A `Link` for any `FashionTo`; a collection path becomes the `$id` route, a studio link may carry a look. */
export function FLink({ to, look, hash, ...rest }: FLinkProps) {
  const col = /^\/rmh-fashion\/collections\/([^/]+)$/.exec(to);
  if (col) return <Link to="/rmh-fashion/collections/$id" params={{ id: col[1]! }} hash={hash} {...rest} />;
  if (to === '/rmh-fashion/studio') return <Link to="/rmh-fashion/studio" search={look ? { look } : {}} {...rest} />;
  return <Link to={to as FashionStaticTo} {...rest} />;
}

function useNavItems(): { to: FashionStaticTo; label: string }[] {
  const { t } = useTranslation('c-rmhfashion');
  return [
    { to: '/rmh-fashion/maison', label: t('nav.maison', { defaultValue: 'The Maison' }) },
    { to: '/rmh-fashion/collections', label: t('nav.collections', { defaultValue: 'Collections' }) },
    { to: '/rmh-fashion/atelier', label: t('nav.atelier', { defaultValue: 'Atelier' }) },
    { to: '/rmh-fashion/studio', label: t('nav.studio', { defaultValue: 'Studio' }) },
    { to: '/rmh-fashion/lookbook', label: t('nav.lookbook', { defaultValue: 'Lookbook' }) },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/* ── controls (pages of a later chunk) ───────────────────────────────────── */

/** `gilt` is the one filled button per view; `line` is the outlined one. */
export function Cta({
  to,
  look,
  children,
  variant = 'gilt',
}: {
  to: FashionTo;
  look?: string;
  children: ReactNode;
  variant?: 'gilt' | 'line';
}) {
  return (
    <FLink to={to} look={look} className={`fcta fcta-${variant}`}>
      <span>{children}</span>
    </FLink>
  );
}

/** The opening frame of an interior page of a later chunk: a mirror arch, the title, a script line and a lede. */
export function PageHero({
  kicker,
  title,
  script,
  lede,
  children,
}: {
  kicker?: string;
  title: string;
  script?: string;
  lede?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <header className="fhero">
      <div className="fhero-arch" aria-hidden="true">
        <span className="fhero-glass" />
        <Rocaille corner="tl" className="fhero-orn" />
        <Rocaille corner="tr" className="fhero-orn" />
      </div>
      <div className="fhero-inner fwrap">
        {kicker ? <p className="f-kicker" data-rise>{kicker}</p> : null}
        <h1 className="f-display" data-rise>
          {title}
        </h1>
        {script ? (
          <p className="f-script" data-rise>
            {script}
          </p>
        ) : null}
        <Bow />
        {lede ? (
          <p className="f-lede" data-rise>
            {lede}
          </p>
        ) : null}
        {children}
      </div>
    </header>
  );
}

/* ── route stitch ────────────────────────────────────────────────────────── */

/**
 * The route-change transition: one stitch drawn left to right (right to left in RTL) under the nav, in the page's
 * accent. Nothing renders on first load, so server HTML and a no-JS visit are never covered; it removes itself when
 * the animation ends and again on a timer, so it can never get stuck.
 */
export function RouteStitch() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const first = useRef(true);
  const [key, setKey] = useState(0);

  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    setKey((k) => k + 1);
    const timer = window.setTimeout(() => setKey(0), 900);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return <div key={key} className="fx-run" aria-hidden="true" onAnimationEnd={(e) => e.target === e.currentTarget && setKey(0)} />;
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

/** Each destination's own accent: the hatch on its pattern piece previews the page it opens. */
const HUES: Record<string, string> = {
  '/rmh-fashion/maison': '#6e1b26',
  '/rmh-fashion/collections': '#a8321f',
  '/rmh-fashion/atelier': '#1f4b39',
  '/rmh-fashion/studio': '#2f5e86',
  '/rmh-fashion/lookbook': '#b0300e',
  '/rmh-fashion/appointments': '#7a5a12',
  '/rmh-fashion': '#6e1b26',
  'galerie-des-glaces': '#2f5e86',
  'petit-trianon': '#4a5e2a',
  'fetes-de-nuit': '#5a3f8a',
  orangerie: '#7a3414',
};

/** The grain-line arrow every pattern piece carries. */
function Grain() {
  return (
    <svg className="fx-grain" viewBox="0 0 12 80" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true" focusable="false" preserveAspectRatio="none">
      <path d="M6 4V76M2 10L6 3L10 10M2 70L6 77L10 70" />
    </svg>
  );
}

export function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef?: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rmhfashion');
  const items = useNavItems();
  const collections = useCollections();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves into the menu, the page behind it is inert, and focus goes back to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rmhf-root main, .rmhf-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef?.current;
    return () => {
      behind.forEach((el) => el.removeAttribute('inert'));
      toggle?.focus();
    };
  }, [open, toggleRef]);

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

  const piece = (to: FashionTo, hue: string, name: string, sub?: string, small?: boolean) => (
    <li key={to}>
      <FLink
        to={to}
        className={`fx-piece${small ? ' fx-piece-sm' : ''}`}
        style={{ ['--hue' as string]: HUES[hue] }}
        aria-current={pathname === to ? 'page' : undefined}
        onClick={onClose}
      >
        <Grain />
        <span className="fx-piece-name">{name}</span>
        {sub ? <span className="fx-piece-sub">{sub}</span> : null}
      </FLink>
    </li>
  );

  return (
    <div id="rmhf-menu" ref={menu} className="fx-menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <nav className="fx-menu-in" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
        <ul className="fx-pieces">
          {items.map((item) => piece(item.to, item.to, item.label))}
          {piece('/rmh-fashion', '/rmh-fashion', t('nav.home', { defaultValue: 'Home' }), undefined, true)}
          {piece('/rmh-fashion/appointments', '/rmh-fashion/appointments', t('footer.appointments', { defaultValue: 'Salons and appointments' }), undefined, true)}
        </ul>
        <h2 className="fx-mono">{t('footer.collections', { defaultValue: 'Collections' })}</h2>
        <ul className="fx-pieces">
          {collections.map((c) => piece(`/rmh-fashion/collections/${c.id}`, c.id, c.copy.name, c.copy.season, true))}
        </ul>
      </nav>
    </div>
  );
}

/** The woven label: wordmark, five destinations, one filled control. It wears the page's ground and ink. */
export function Nav() {
  const { t } = useTranslation('c-rmhfashion');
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
      <header className="fx-nav">
        <div className="fx-nav-in">
          <Link className="fx-brand" to="/rmh-fashion" aria-label={t('home-label', { defaultValue: 'RMH Fashion home' })}>
            <span className="fx-mono-mark" aria-hidden="true">
              RF
            </span>
            <span>{t('brand', { defaultValue: 'RMH Fashion' })}</span>
          </Link>
          <nav className="fx-links" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <Link key={item.to} to={item.to} className="fx-link-nav" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="fx-end">
            <Link className="fx-book" to="/rmh-fashion/appointments">
              {t('book-fitting', { defaultValue: 'Book a fitting' })}
            </Link>
            <button
              ref={toggle}
              type="button"
              className="fx-toggle"
              aria-expanded={open}
              aria-controls="rmhf-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('nav.close', { defaultValue: 'Close' }) : t('nav.open', { defaultValue: 'Menu' })}
            </button>
          </div>
        </div>
        <div className="fx-stitch" aria-hidden="true" />
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer ──────────────────────────────────────────────────────────────── */

/** Five wash-care style marks, drawn for the house: decoration only. */
function CareMarks() {
  const p = { viewBox: '0 0 28 28', fill: 'none', stroke: 'currentColor', strokeWidth: 1.5 } as const;
  return (
    <div className="fx-care" aria-hidden="true">
      <svg {...p}>
        <path d="M3 9h22l-3 14H6z" />
        <path d="M8 14q2-2 4 0t4 0 4 0" />
      </svg>
      <svg {...p}>
        <path d="M14 3L26 25H2z" />
      </svg>
      <svg {...p}>
        <rect x="3" y="3" width="22" height="22" />
        <circle cx="14" cy="14" r="8" />
      </svg>
      <svg {...p}>
        <path d="M2 22h24V16Q24 8 14 8H4z" />
        <circle cx="9" cy="16" r="1" />
      </svg>
      <svg {...p}>
        <circle cx="14" cy="14" r="11" />
        <circle cx="14" cy="14" r="5" />
      </svg>
    </div>
  );
}

/** A wash-care label sewn on with the page's stitch. */
export function Footer() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  return (
    <footer className="fx-foot">
      <div className="fx-stitch" aria-hidden="true" />
      <div className="fx-wrap">
        <div className="fx-foot-in">
          <div>
            <p className="fx-foot-line">{t('footer.line', { defaultValue: 'Cut from the body outward.' })}</p>
            <CareMarks />
          </div>
          <div>
            <h2 className="fx-mono">{t('footer.collections', { defaultValue: 'Collections' })}</h2>
            <ul>
              {COLLECTION_IDS.map((id) => (
                <li key={id}>
                  <FLink to={`/rmh-fashion/collections/${id}`} className="fx-link">
                    {collections.find((c) => c.id === id)?.copy.name}
                  </FLink>
                </li>
              ))}
            </ul>
          </div>
          <div>
            <h2 className="fx-mono">{t('footer.house', { defaultValue: 'The house' })}</h2>
            <ul>
              <li>
                <Link to="/rmh-fashion/maison" className="fx-link">
                  {t('nav.maison', { defaultValue: 'The Maison' })}
                </Link>
              </li>
              <li>
                <Link to="/rmh-fashion/atelier" className="fx-link">
                  {t('nav.atelier', { defaultValue: 'Atelier' })}
                </Link>
              </li>
              <li>
                <Link to="/rmh-fashion/studio" className="fx-link">
                  {t('nav.studio', { defaultValue: 'Studio' })}
                </Link>
              </li>
              <li>
                <Link to="/rmh-fashion/lookbook" className="fx-link">
                  {t('nav.lookbook', { defaultValue: 'Lookbook' })}
                </Link>
              </li>
              <li>
                <Link to="/rmh-fashion/appointments" className="fx-link">
                  {t('footer.appointments', { defaultValue: 'Salons and appointments' })}
                </Link>
              </li>
            </ul>
          </div>
          <div>
            <h2 className="fx-mono">{t('footer.fibre', { defaultValue: 'Content' })}</h2>
            <p className="fx-foot-note">
              {t('footer.note', {
                defaultValue:
                  'Every look on this site is dressed in your browser from the same wardrobe as the studio. Nothing here is for sale, and the salons and appointments are fictional.',
              })}
            </p>
          </div>
        </div>
        <div className="fx-foot-bottom">
          <span>{t('footer.copyright', { defaultValue: '© 2026 RMH Fashion · An RMH Studios company' })}</span>
          <a href="/" className="fx-link">
            {t('footer.back', { defaultValue: '← RMH Studios' })}
          </a>
        </div>
      </div>
    </footer>
  );
}
