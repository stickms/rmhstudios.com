/**
 * RMH Fashion — the microsite's own furniture (rmh-fashion.css): `Nav` with its `MenuOverlay`, `Footer`,
 * `PageWipe` (a silk curtain drawn across on a route change), `Cta`, `FLink` and `PageHero`.
 *
 * Everything here renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COLLECTION_IDS } from '@/lib/fashion/collection-ids';
import { useCollections } from './copy';
import { Bow, Rocaille, Rosette } from './ornament';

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

/* ── controls ────────────────────────────────────────────────────────────── */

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

/** The opening frame of an interior page: a mirror arch, the title in Italiana, a script line and a lede. */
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

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * Two silk curtains drawn across and back once per route change (600ms; a 120ms fade under reduced motion, in
 * CSS). Nothing renders on first load, so server HTML and a no-JS visit are never covered; it removes itself
 * when the animation ends and again on a timer, so it can never get stuck.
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
    const timer = window.setTimeout(() => setKey(0), 900);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return (
    <div key={key} className="fwipe" aria-hidden="true" onAnimationEnd={(e) => e.target === e.currentTarget && setKey(0)}>
      <span className="fwipe-drape fwipe-start" />
      <span className="fwipe-drape fwipe-end" />
    </div>
  );
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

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

  return (
    <div id="rmhf-menu" ref={menu} className="fmenu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <Rosette className="fmenu-rosette" />
      <nav className="fmenu-inner" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
        <Link to="/rmh-fashion" className="fmenu-link" aria-current={pathname === '/rmh-fashion' ? 'page' : undefined} onClick={onClose}>
          {t('nav.home', { defaultValue: 'Home' })}
        </Link>
        {items.map((item) => (
          <Link key={item.to} to={item.to} className="fmenu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
            {item.label}
          </Link>
        ))}
        <Link to="/rmh-fashion/appointments" className="fmenu-book" onClick={onClose}>
          {t('book-fitting', { defaultValue: 'Book a fitting' })}
        </Link>
      </nav>
    </div>
  );
}

/** Transparent over the hero, ivory silk after 60px; hides on scroll down and returns on scroll up. */
export function Nav() {
  const { t } = useTranslation('c-rmhfashion');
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
      <header className="fnav" data-solid={solid || open ? 'true' : 'false'} data-hidden={hidden && !open ? 'true' : 'false'}>
        <div className="fnav-inner">
          <Link className="fnav-brand" to="/rmh-fashion" aria-label={t('home-label', { defaultValue: 'RMH Fashion home' })}>
            <span className="fnav-monogram" aria-hidden="true">
              RF
            </span>
            <span>{t('brand', { defaultValue: 'RMH Fashion' })}</span>
          </Link>
          <nav className="fnav-links" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <Link key={item.to} to={item.to} className="flink" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="fnav-end">
            <Link className="fcta fcta-line fnav-cta" to="/rmh-fashion/appointments">
              <span>{t('book-fitting', { defaultValue: 'Book a fitting' })}</span>
            </Link>
            <button
              ref={toggle}
              type="button"
              className="fnav-toggle"
              aria-expanded={open}
              aria-controls="rmhf-menu"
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
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  return (
    <footer className="ffoot">
      <div className="lace lace-top" aria-hidden="true" />
      <div className="fwrap ffoot-inner">
        <p className="f-script ffoot-line">{t('footer.line', { defaultValue: 'Cut from the body outward.' })}</p>
        <Bow />
        <div className="ffoot-cols">
          <div className="ffoot-col">
            <h2 className="f-kicker">{t('footer.collections', { defaultValue: 'Collections' })}</h2>
            {COLLECTION_IDS.map((id) => (
              <FLink key={id} to={`/rmh-fashion/collections/${id}`} className="flink">
                {collections.find((c) => c.id === id)?.copy.name}
              </FLink>
            ))}
          </div>
          <div className="ffoot-col">
            <h2 className="f-kicker">{t('footer.house', { defaultValue: 'The house' })}</h2>
            <Link to="/rmh-fashion/maison" className="flink">{t('nav.maison', { defaultValue: 'The Maison' })}</Link>
            <Link to="/rmh-fashion/atelier" className="flink">{t('nav.atelier', { defaultValue: 'Atelier' })}</Link>
            <Link to="/rmh-fashion/studio" className="flink">{t('nav.studio', { defaultValue: 'Studio' })}</Link>
            <Link to="/rmh-fashion/lookbook" className="flink">{t('nav.lookbook', { defaultValue: 'Lookbook' })}</Link>
            <Link to="/rmh-fashion/appointments" className="flink">{t('footer.appointments', { defaultValue: 'Salons and appointments' })}</Link>
          </div>
          <div className="ffoot-col ffoot-note">
            <p>
              {t('footer.note', {
                defaultValue:
                  'Every look on this site is dressed in your browser from the same wardrobe as the studio. Nothing here is for sale, and the salons and appointments are fictional.',
              })}
            </p>
          </div>
        </div>
        <div className="ffoot-bottom">
          <span>{t('footer.copyright', { defaultValue: '© 2026 RMH Fashion · An RMH Studios company' })}</span>
          <a className="flink" href="/">
            {t('footer.back', { defaultValue: '← RMH Studios' })}
          </a>
        </div>
      </div>
    </footer>
  );
}
