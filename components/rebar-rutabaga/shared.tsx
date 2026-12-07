/**
 * Rebar & Rutabaga — the banquet site's own furniture: nav and its menu
 * overlay, footer, the velvet curtain that crosses on a route change, page
 * heads, the closing band and the typed link every page uses.
 *
 * Everything renders whole in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Candle, Cartouche, Frame, PeelRule, Rosette } from './ornament';

/** Every fixed page of the site. Course pages are `/rebar-rutabaga/menu/<id>`. */
export type RrStaticTo =
  | '/rebar-rutabaga'
  | '/rebar-rutabaga/menu'
  | '/rebar-rutabaga/house'
  | '/rebar-rutabaga/rooms'
  | '/rebar-rutabaga/kitchen'
  | '/rebar-rutabaga/cellar'
  | '/rebar-rutabaga/reservations'
  | '/rebar-rutabaga/private-dining'
  | '/rebar-rutabaga/visit';
export type RrTo = RrStaticTo | `/rebar-rutabaga/menu/${string}`;

type RrLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & { to: RrTo };

/** A `Link` for any page of the site; a course path becomes the `$course` route. */
export function RrLink({ to, ...rest }: RrLinkProps) {
  const course = /^\/rebar-rutabaga\/menu\/([^/]+)$/.exec(to);
  if (course) return <Link to="/rebar-rutabaga/menu/$course" params={{ course: course[1]! }} {...rest} />;
  return <Link to={to as RrStaticTo} {...rest} />;
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rebar-rutabaga') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/** The site's pages in the order a guest reads them, with the numeral each carries in the menu. */
function useNavItems(): { to: RrStaticTo; label: string; numeral: string }[] {
  const { t } = useTranslation('c-rebar-rutabaga');
  return [
    { to: '/rebar-rutabaga/menu', numeral: 'I', label: t('site.nav.menu', { defaultValue: 'The menu' }) },
    { to: '/rebar-rutabaga/house', numeral: 'II', label: t('site.nav.house', { defaultValue: 'The house' }) },
    { to: '/rebar-rutabaga/rooms', numeral: 'III', label: t('site.nav.rooms', { defaultValue: 'The rooms' }) },
    { to: '/rebar-rutabaga/kitchen', numeral: 'IV', label: t('site.nav.kitchen', { defaultValue: 'The kitchen' }) },
    { to: '/rebar-rutabaga/cellar', numeral: 'V', label: t('site.nav.cellar', { defaultValue: 'The cellar' }) },
    {
      to: '/rebar-rutabaga/private-dining',
      numeral: 'VI',
      label: t('site.nav.private', { defaultValue: 'Private dining' }),
    },
    { to: '/rebar-rutabaga/visit', numeral: 'VII', label: t('site.nav.visit', { defaultValue: 'Visit' }) },
  ];
}

/** The wordmark: the name in Alegreya with the ampersand in blackletter. */
export function Wordmark({ className = '' }: { className?: string }) {
  return (
    <span className={`rr-wordmark ${className}`.trim()}>
      Rebar <span className="rr-amp">&amp;</span> Rutabaga
    </span>
  );
}

/* ── curtain ───────────────────────────────────────────────────────────── */

/**
 * Two velvet panels with a gilt fringe draw across and part again once per
 * route change (600ms; a 150ms fade under reduced motion, in CSS). Nothing
 * renders on first load, so server HTML is never covered; it removes itself on
 * animation end and again on a timer, so it can never get stuck.
 */
export function Curtain() {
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
    <div key={key} className="rr-curtain" aria-hidden="true" onAnimationEnd={(e) => e.target === e.currentTarget && setKey(0)}>
      <span className="rr-curtain-panel rr-curtain-a" />
      <span className="rr-curtain-panel rr-curtain-b" />
    </div>
  );
}

/* ── nav and menu ──────────────────────────────────────────────────────── */

function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves in, the page behind goes inert, and focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rr-root main, .rr-root footer'));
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

  return (
    <div id="rr-menu" ref={menu} className="rr-menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <Frame className="rr-menu-frame">
        <nav className="rr-menu-inner" aria-label={t('site.nav.menuLabel', { defaultValue: 'Site menu' })}>
          <ol className="rr-menu-list">
            {items.map((item) => (
              <li key={item.to}>
                <Link to={item.to} className="rr-menu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
                  <span className="rr-menu-num" aria-hidden="true">
                    {item.numeral}
                  </span>
                  <span>{item.label}</span>
                </Link>
              </li>
            ))}
          </ol>
          <div className="rr-menu-side">
            <Candle className="rr-menu-candle" />
            <Link to="/rebar-rutabaga/reservations" className="rr-btn rr-btn-gilt" onClick={onClose}>
              {t('site.nav.reserve', { defaultValue: 'Reserve a table' })}
            </Link>
            <p className="rr-small">
              {t('site.nav.hours', { defaultValue: 'Wednesday to Saturday · seatings at 17:30 and 20:45' })}
            </p>
          </div>
        </nav>
      </Frame>
    </div>
  );
}

/** Clear over the opening tableau, velvet once the page moves; hides on the way down, returns on the way up. */
export function Nav() {
  const { t } = useTranslation('c-rebar-rutabaga');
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
      if (y > lastY.current + 4 && y > 180) setHidden(true);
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
      <header className="rr-nav" data-solid={solid || open ? 'true' : 'false'} data-hidden={hidden && !open ? 'true' : 'false'}>
        <div className="rr-nav-inner">
          <Link className="rr-nav-brand" to="/rebar-rutabaga" aria-label={t('site.nav.home', { defaultValue: 'Rebar & Rutabaga, the front page' })}>
            <Wordmark />
          </Link>
          <nav className="rr-nav-links" aria-label={t('site.nav.primary', { defaultValue: 'Primary' })}>
            {items.slice(0, 5).map((item) => (
              <Link key={item.to} to={item.to} className="rr-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="rr-nav-end">
            <Link className="rr-btn rr-btn-gilt rr-nav-cta" to="/rebar-rutabaga/reservations">
              {t('site.nav.reserveShort', { defaultValue: 'Reserve' })}
            </Link>
            <button
              ref={toggle}
              type="button"
              className="rr-nav-toggle"
              aria-expanded={open}
              aria-controls="rr-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('site.nav.close', { defaultValue: 'Close' }) : t('site.nav.open', { defaultValue: 'Menu' })}
            </button>
          </div>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer ────────────────────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const items = useNavItems();
  return (
    <footer className="rr-footer">
      <div className="rr-wrap">
        <PeelRule />
        <div className="rr-footer-grid">
          <div className="rr-footer-house">
            <Rosette className="rr-footer-rosette" />
            <p className="rr-footer-name">
              <Wordmark />
            </p>
            <address className="rr-footer-address">
              {t('site.footer.street', { defaultValue: 'Verkstadsgatan 4, 417 07 Göteborg, Sverige' })}
              <br />
              <a className="rr-link" href="tel:+4631181463">
                +46 31 18 14 63
              </a>
              <br />
              <a className="rr-link" href="mailto:bord@rebarochrutabaga.se">
                bord@rebarochrutabaga.se
              </a>
            </address>
          </div>
          <div className="rr-footer-col">
            <h2 className="rr-label">{t('site.footer.pages', { defaultValue: 'The house' })}</h2>
            <ul>
              {items.map((item) => (
                <li key={item.to}>
                  <Link to={item.to} className="rr-link">
                    {item.label}
                  </Link>
                </li>
              ))}
              <li>
                <Link to="/rebar-rutabaga/reservations" className="rr-link">
                  {t('site.footer.reservations', { defaultValue: 'Reservations' })}
                </Link>
              </li>
            </ul>
          </div>
          <div className="rr-footer-col">
            <h2 className="rr-label">{t('site.footer.hoursTitle', { defaultValue: 'Service' })}</h2>
            <dl className="rr-footer-hours">
              <div>
                <dt>{t('site.footer.nights', { defaultValue: 'Nights' })}</dt>
                <dd>{t('site.footer.nightsValue', { defaultValue: 'Wednesday to Saturday' })}</dd>
              </div>
              <div>
                <dt>{t('site.footer.seatings', { defaultValue: 'Seatings' })}</dt>
                <dd>17:30 · 20:45</dd>
              </div>
              <div>
                <dt>{t('site.footer.closed', { defaultValue: 'Closed' })}</dt>
                <dd>{t('site.footer.closedValue', { defaultValue: 'July, and the week of midsummer' })}</dd>
              </div>
            </dl>
          </div>
        </div>
        <div className="rr-footer-bottom">
          <span className="rr-small">{t('site.footer.colophon', { defaultValue: 'A kitchen by RMH Studios. Two stars. Nine spheres.' })}</span>
          <a className="rr-link rr-small" href="/">
            {t('site.footer.studios', { defaultValue: '← RMH Studios' })}
          </a>
        </div>
      </div>
    </footer>
  );
}

/* ── page furniture ────────────────────────────────────────────────────── */

/**
 * The opening of an interior page: kicker in a cartouche, title, standfirst, and
 * an optional tableau (an ornament or picture) beside it.
 */
export function PageHead({
  kicker,
  title,
  lede,
  aside,
  children,
}: {
  kicker: string;
  title: string;
  lede?: ReactNode;
  aside?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="rr-phead">
      <div className="rr-phead-light" aria-hidden="true" />
      <div className="rr-wrap rr-phead-inner">
        <div className="rr-phead-text">
          <Cartouche>{kicker}</Cartouche>
          <h1 className="rr-display" data-rr-rise="">
            {title}
          </h1>
          {lede ? (
            <p className="rr-lede" data-rr-rise="">
              {lede}
            </p>
          ) : null}
          {children}
        </div>
        {aside ? <div className="rr-phead-aside">{aside}</div> : null}
      </div>
      <div className="rr-wrap">
        <PeelRule />
      </div>
    </section>
  );
}

/** A section title with its kicker, used down every page. */
export function SectionHead({ kicker, title, id, lede }: { kicker?: string; title: string; id?: string; lede?: ReactNode }) {
  return (
    <header className="rr-shead">
      {kicker ? <Cartouche>{kicker}</Cartouche> : null}
      <h2 className="rr-title" id={id} data-rr-rise="">
        {title}
      </h2>
      {lede ? (
        <p className="rr-lede" data-rr-rise="">
          {lede}
        </p>
      ) : null}
    </header>
  );
}

/** The foot of a page: a closing line under candlelight, then the way to a table. */
export function ClosingBand({ line, body, children }: { line: string; body?: string; children?: ReactNode }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-closing">
      <div className="rr-closing-light" aria-hidden="true" />
      <div className="rr-wrap rr-closing-inner">
        <Candle className="rr-closing-candle" />
        <p className="rr-title rr-closing-line" data-rr-rise="">
          {line}
        </p>
        {body ? (
          <p className="rr-lede" data-rr-rise="">
            {body}
          </p>
        ) : null}
        <div className="rr-closing-actions">
          {children ?? (
            <Link to="/rebar-rutabaga/reservations" className="rr-btn rr-btn-gilt">
              {t('site.closing.reserve', { defaultValue: 'Take a table' })}
            </Link>
          )}
        </div>
      </div>
    </section>
  );
}

/** Format kronor in the reader's locale: the restaurant charges SEK wherever you read from. */
export function useKronor(): (amount: number) => string {
  const { i18n } = useTranslation('c-rebar-rutabaga');
  return useCallback(
    (amount: number) =>
      new Intl.NumberFormat(i18n.language || 'en', { style: 'currency', currency: 'SEK', maximumFractionDigits: 0 }).format(amount),
    [i18n.language],
  );
}
