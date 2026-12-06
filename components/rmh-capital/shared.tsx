/**
 * RMH Capital — the Palazzo's furniture: the typed link, the nav and its menu,
 * the footer, the route-change curtain, and the parts every page is built from
 * (page hero, section head, figures, ledger, tombstone, quote, satire notice).
 *
 * The microsite uses nothing from the main site's UI: no shell, no primitives,
 * no site tokens. Everything renders complete in server HTML; scripts only add
 * behaviour, and motion is attached by data attributes (motion/Page.tsx).
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, CSSProperties, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AcanthusRule, Coffers, Frame, Medallion, roman } from './ornament';
import type { EmblemKind } from './ornament';
import { BUSINESS_IDS, businessName } from './content/businesses';
import type { Deal } from './content/deals';
import type { Figure, Term } from './content/t';

/** A CSS custom property in a `style` prop, without a cast at every call site. */
export function cssVars(vars: Record<`--${string}`, string | number>): CSSProperties {
  return vars as CSSProperties;
}

/* ── links ───────────────────────────────────────────────────────────────── */

export type CapStaticTo =
  | '/rmh-capital'
  | '/rmh-capital/firm'
  | '/rmh-capital/strategy'
  | '/rmh-capital/history'
  | '/rmh-capital/governance'
  | '/rmh-capital/businesses'
  | '/rmh-capital/deals'
  | '/rmh-capital/insights'
  | '/rmh-capital/careers'
  | '/rmh-capital/contact';
export type CapTo =
  | CapStaticTo
  | `/rmh-capital/businesses/${string}`
  | `/rmh-capital/deals/${string}`
  | `/rmh-capital/insights/${string}`;

type CapLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
  to: CapTo;
  search?: { type?: string };
  hash?: string;
};

/** A `Link` for any `CapTo`; a dynamic path becomes its typed `$param` route. */
export function CapLink({ to, search, hash, ...rest }: CapLinkProps) {
  const biz = /^\/rmh-capital\/businesses\/([^/]+)$/.exec(to);
  if (biz) return <Link to="/rmh-capital/businesses/$id" params={{ id: biz[1]! }} hash={hash} {...rest} />;
  const deal = /^\/rmh-capital\/deals\/([^/]+)$/.exec(to);
  if (deal) return <Link to="/rmh-capital/deals/$id" params={{ id: deal[1]! }} hash={hash} {...rest} />;
  const ins = /^\/rmh-capital\/insights\/([^/]+)$/.exec(to);
  if (ins) return <Link to="/rmh-capital/insights/$slug" params={{ slug: ins[1]! }} hash={hash} {...rest} />;
  if (to === '/rmh-capital/contact')
    return <Link to="/rmh-capital/contact" search={search ?? {}} hash={hash} {...rest} />;
  return <Link to={to as CapStaticTo} hash={hash} {...rest} />;
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rmh-capital') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/* ── controls ────────────────────────────────────────────────────────────── */

/** `gilt` is the one filled button per view; `line` the outlined one. */
export function Cta({
  to,
  children,
  variant = 'gilt',
  search,
}: {
  to: CapTo;
  children: ReactNode;
  variant?: 'gilt' | 'line';
  search?: { type?: string };
}) {
  return (
    <CapLink to={to} search={search} className={`cta cta--${variant}`}>
      <span>{children}</span>
      <svg viewBox="0 0 24 12" aria-hidden="true" focusable="false" className="cta-arrow">
        <path d="M0 6h20M15 1l6 5-6 5" fill="none" stroke="currentColor" strokeWidth="1.3" />
      </svg>
    </CapLink>
  );
}

/* ── page parts ──────────────────────────────────────────────────────────── */

/**
 * The opening of an interior page: a coffered ceiling in perspective, a struck
 * medallion, the title in display Bodoni and a lede, closed by an acanthus rule.
 */
export function PageHero({
  eyebrow,
  title,
  lede,
  emblem = 'hexagon',
  legend,
  children,
}: {
  eyebrow: string;
  title: string;
  lede?: string;
  emblem?: EmblemKind;
  legend?: string;
  children?: ReactNode;
}) {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <header className="phero">
      <div className="phero-vault" aria-hidden="true">
        <div className="phero-ceiling" data-parallax="0.3">
          <Coffers />
        </div>
      </div>
      <div className="wrap phero-inner">
        <Medallion
          emblem={emblem}
          strike
          className="phero-medal"
          legend={legend ?? t('hb-legend-default', { defaultValue: 'RMH · CAPITAL · PATIENTIA · MMXXVI' })}
        />
        <p className="eyebrow" data-rise="">
          {eyebrow}
        </p>
        <h1 className="t-display phero-title" data-rise="">
          {title}
        </h1>
        {lede ? (
          <p className="t-lede phero-lede" data-rise="">
            {lede}
          </p>
        ) : null}
        {children}
      </div>
      <AcanthusRule className="phero-rule" />
    </header>
  );
}

/** A section's heading block: an eyebrow, the heading and an optional lede. */
export function SectionHead({
  eyebrow,
  title,
  lede,
  id,
  as: H = 'h2',
  className = '',
}: {
  eyebrow?: string;
  title: string;
  lede?: string;
  id?: string;
  as?: 'h2' | 'h3';
  className?: string;
}) {
  return (
    <div className={`shead ${className}`.trim()} data-rise="">
      {eyebrow ? <p className="eyebrow">{eyebrow}</p> : null}
      <H className="t-section" id={id}>
        {title}
      </H>
      {lede ? <p className="t-lede">{lede}</p> : null}
    </div>
  );
}

/** A figure printed as text, never drawn by a counter, so every browser shows the real number. */
export function Amount({ value, unit }: { value: string; unit?: string }) {
  return (
    <>
      {value}
      {unit ? (
        <>
          {' '}
          <span className="amount-unit">{unit}</span>
        </>
      ) : null}
    </>
  );
}

export function Figures({ figures, className = '' }: { figures: Figure[]; className?: string }) {
  return (
    <dl className={`figures ${className}`.trim()} data-rise-group="">
      {figures.map((f, i) => (
        <div className="figure" key={i}>
          <dt className="figure-n gilt-text">
            <Amount value={f.value} unit={f.unit} />
          </dt>
          <dd className="figure-k">{f.label}</dd>
        </div>
      ))}
    </dl>
  );
}

/**
 * A page of the firm's ledger: terms on ruled lines with folio numerals, in a
 * gilded frame on marble. Rows ink in as it enters (`data-ink`).
 */
export function Ledger({ caption, rows, className = '' }: { caption: string; rows: Term[]; className?: string }) {
  return (
    <Frame tone="marble" className={`ledger-frame ${className}`.trim()}>
      <table className="ledger" data-ink="">
        <caption className="ledger-caption">{caption}</caption>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i}>
              <th scope="row">
                <span className="ledger-folio" aria-hidden="true">
                  {roman(i + 1)}
                </span>
                {r.k}
              </th>
              <td>{r.v}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Frame>
  );
}

/** A quotation in a cartouche, with its attribution. */
export function Quote({ text, by }: { text: string; by?: string }) {
  return (
    <figure className="cquote" data-rise="">
      <span className="cquote-mark" aria-hidden="true">
        “
      </span>
      <blockquote className="cquote-text">{text}</blockquote>
      {by ? <figcaption className="cquote-by">{by}</figcaption> : null}
    </figure>
  );
}

/** RMH Capital is a parody. Every page that names a deal carries this. */
export function SatireNotice() {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <p className="notice">
      {t('satire-notice', {
        defaultValue:
          'RMH Capital is a work of satire. The transactions described on this site are fictional. No company or individual named has any connection to them.',
      })}
    </p>
  );
}

/** A transaction's tombstone, framed in gilt, linking to its own page. */
export function Tombstone({ deal }: { deal: Deal }) {
  const { t } = useTranslation('c-rmh-capital');
  const tb = deal.tomb;
  return (
    <CapLink to={`/rmh-capital/deals/${deal.id}`} className="tomb" id={deal.id}>
      <Frame className="tomb-frame">
        <p className="tomb-record">{tb.record}</p>
        <p className="tomb-date">{tb.date}</p>
        <h3 className="tomb-parties">{tb.parties}</h3>
        <p className="tomb-amount gilt-text">
          <Amount value={tb.amount.value} unit={tb.amount.unit} />
        </p>
        <p className="tomb-what">{tb.what}</p>
        <span className="tomb-rule" aria-hidden="true" />
        <p className="tomb-role">
          <b>{tb.firm}</b>
          <span>{tb.role}</span>
        </p>
        <span className="tomb-go">{t('tomb-read', { defaultValue: 'Read the transaction' })}</span>
      </Frame>
    </CapLink>
  );
}

/* ── route-change curtain ────────────────────────────────────────────────── */

/**
 * A porphyry curtain that falls and lifts once per route change (CSS, 700ms; a
 * short fade under reduced motion). Nothing renders on first load, so server
 * HTML and a no-JS visit are never covered; it removes itself when its
 * animation ends and again on a timer, so it can never stick.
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
  return <div key={key} className="rc-curtain" aria-hidden="true" onAnimationEnd={() => setKey(0)} />;
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

function useNavItems(): { to: CapStaticTo; label: string }[] {
  const { t } = useTranslation('c-rmh-capital');
  return [
    { to: '/rmh-capital/firm', label: t('nav-our-firm', { defaultValue: 'Our Firm' }) },
    { to: '/rmh-capital/businesses', label: t('nav-businesses', { defaultValue: 'Businesses' }) },
    { to: '/rmh-capital/deals', label: t('nav-deals', { defaultValue: 'Deals' }) },
    { to: '/rmh-capital/insights', label: t('nav-insights', { defaultValue: 'Insights' }) },
    { to: '/rmh-capital/careers', label: t('nav-careers', { defaultValue: 'Careers' }) },
  ];
}

function useMoreItems(): { to: CapStaticTo; label: string }[] {
  const { t } = useTranslation('c-rmh-capital');
  return [
    { to: '/rmh-capital/strategy', label: t('nav-strategy', { defaultValue: 'Strategy' }) },
    { to: '/rmh-capital/history', label: t('nav-history', { defaultValue: 'History' }) },
    { to: '/rmh-capital/governance', label: t('nav-governance', { defaultValue: 'Governance' }) },
    { to: '/rmh-capital/contact', label: t('nav-contact', { defaultValue: 'Contact' }) },
  ];
}

export function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rmh-capital');
  const items = useNavItems();
  const more = useMoreItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves into the menu, the page behind it is inert, and focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rmhc-root main, .rmhc-root footer'));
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
    <div id="rc-menu" ref={menu} className="rc-menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <div className="rc-menu-vault" aria-hidden="true">
        <Coffers />
      </div>
      <nav className="rc-menu-inner wrap" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
        <ol className="rc-menu-main">
          {items.map((item, i) => (
            <li key={item.to}>
              <Link to={item.to} className="rc-menu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
                <span className="rc-menu-num" aria-hidden="true">
                  {roman(i + 1)}
                </span>
                {item.label}
              </Link>
            </li>
          ))}
        </ol>
        <div className="rc-menu-side">
          <p className="eyebrow">{t('nav-the-firm', { defaultValue: 'The firm' })}</p>
          {more.map((item) => (
            <Link key={item.to} to={item.to} aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
              {item.label}
            </Link>
          ))}
          <p className="eyebrow">{t('nav-businesses', { defaultValue: 'Businesses' })}</p>
          {BUSINESS_IDS.map((id) => (
            <CapLink key={id} to={`/rmh-capital/businesses/${id}`} onClick={onClose}>
              {businessName(t, id)}
            </CapLink>
          ))}
        </div>
      </nav>
    </div>
  );
}

/** Transparent over the hero, porphyry after 80px; hides on scroll down and returns on scroll up. */
export function Nav() {
  const { t } = useTranslation('c-rmh-capital');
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
      setSolid(y > 80);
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
      <header
        className="rc-nav"
        data-solid={solid || open ? 'true' : 'false'}
        data-hidden={hidden && !open ? 'true' : 'false'}
      >
        <div className="rc-nav-inner">
          <Link
            className="rc-brand"
            to="/rmh-capital"
            aria-label={t('rmh-capital-home', { defaultValue: 'RMH Capital home' })}
          >
            <Medallion className="rc-brand-mark" legend="RMH · CAPITAL · RMH · CAPITAL ·" />
            <span className="rc-brand-word">RMH Capital</span>
          </Link>
          <nav className="rc-nav-links" aria-label={t('nav-primary', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <Link key={item.to} to={item.to} aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="rc-nav-end">
            <Link className="rc-nav-contact" to="/rmh-capital/contact" search={{}}>
              {t('nav-contact', { defaultValue: 'Contact' })}
            </Link>
            <button
              ref={toggle}
              type="button"
              className="rc-nav-toggle"
              aria-expanded={open}
              aria-controls="rc-menu"
              onClick={() => setOpen((o) => !o)}
            >
              {open ? t('close-menu', { defaultValue: 'Close' }) : t('open-menu-word', { defaultValue: 'Menu' })}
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
  const { t } = useTranslation('c-rmh-capital');
  return (
    <footer className="rc-footer">
      <div className="rc-footer-vault" aria-hidden="true">
        <Coffers />
      </div>
      <div className="wrap rc-footer-inner">
        <div className="rc-footer-crest">
          <Medallion
            className="rc-footer-medal"
            legend={t('hb-legend-default', { defaultValue: 'RMH · CAPITAL · PATIENTIA · MMXXVI' })}
          />
          <p className="rc-footer-motto">
            <span className="script">{t('hb-footer-motto-script', { defaultValue: 'Patientia' })}</span>
            <span>{t('hb-footer-motto', { defaultValue: 'Capital that waits is capital that compounds.' })}</span>
          </p>
        </div>
        <AcanthusRule />
        <div className="rc-footer-cols">
          <div className="rc-footer-col">
            <h2 className="rc-footer-h">{t('nav-businesses', { defaultValue: 'Businesses' })}</h2>
            {BUSINESS_IDS.map((id) => (
              <CapLink key={id} to={`/rmh-capital/businesses/${id}`}>
                {businessName(t, id)}
              </CapLink>
            ))}
          </div>
          <div className="rc-footer-col">
            <h2 className="rc-footer-h">{t('footer-firm-heading', { defaultValue: 'Firm' })}</h2>
            <Link to="/rmh-capital/firm">{t('nav-our-firm', { defaultValue: 'Our Firm' })}</Link>
            <Link to="/rmh-capital/strategy">{t('nav-strategy', { defaultValue: 'Strategy' })}</Link>
            <Link to="/rmh-capital/history">{t('nav-history', { defaultValue: 'History' })}</Link>
            <Link to="/rmh-capital/governance">{t('nav-governance', { defaultValue: 'Governance' })}</Link>
            <Link to="/rmh-capital/careers">{t('nav-careers', { defaultValue: 'Careers' })}</Link>
          </div>
          <div className="rc-footer-col">
            <h2 className="rc-footer-h">{t('hb-footer-record', { defaultValue: 'Record' })}</h2>
            <Link to="/rmh-capital/deals">{t('nav-deals', { defaultValue: 'Deals' })}</Link>
            <Link to="/rmh-capital/insights">{t('nav-insights', { defaultValue: 'Insights' })}</Link>
            <a href="/rmh-capital-board-book.html">{t('operating-atlas', { defaultValue: 'Operating Atlas' })}</a>
          </div>
          <div className="rc-footer-col">
            <h2 className="rc-footer-h">{t('footer-connect-heading', { defaultValue: 'Connect' })}</h2>
            <Link to="/rmh-capital/contact" search={{ type: 'Media' }}>
              {t('media-inquiries', { defaultValue: 'Media inquiries' })}
            </Link>
            <Link to="/rmh-capital/contact" search={{ type: 'Investment Banking' }}>
              {t('banking-inquiries', { defaultValue: 'Banking inquiries' })}
            </Link>
            <Link to="/rmh-capital/careers">{t('open-roles', { defaultValue: 'Open roles' })}</Link>
          </div>
        </div>
        <div className="rc-footer-bottom">
          <span>{t('copyright', { defaultValue: '© 2026 RMH Capital LLC. All rights reserved.' })}</span>
          <a className="rc-footer-back" href="/">
            {t('hb-back-to-studios', { defaultValue: '← RMH Studios' })}
          </a>
        </div>
        <p className="disclaimer">
          {t('disclaimer', {
            defaultValue:
              'This website is for informational purposes only and does not constitute an offer to sell or a solicitation to buy securities. RMH Capital and its businesses provide services subject to applicable law and regulation; nothing herein is investment, legal, or tax advice. Certain content is illustrative. RMH Capital, RMHCombinator, and the RMH geometric mark are trademarks of RMH Capital LLC.',
          })}
        </p>
        <p className="disclaimer">
          {t('satire-notice', {
            defaultValue:
              'RMH Capital is a work of satire. The transactions described on this site are fictional. No company or individual named has any connection to them.',
          })}
        </p>
      </div>
    </footer>
  );
}
