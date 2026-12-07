/**
 * RMH PMC — shared furniture for the dark, full-bleed system (rmh-pmc.css).
 *
 * `Nav` (transparent over the hero, solid after 80px, hides on scroll down) with
 * its `MenuOverlay`, `Footer`, `PageWipe` (450ms black wipe on route change),
 * `Cta`, `SectionRule` and `PageHero`. The motion primitives live in `./motion`.
 *
 * Everything here renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { RefObject } from 'react';
import type { AnchorHTMLAttributes, ReactNode, Ref } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { RedactReveal } from './motion/RedactReveal';
import { Lines } from './motion/Lines';
import { useMagnetic } from './motion/useMagnetic';
import { BackgroundVideo } from './motion/BackgroundVideo';
import { Aperture } from './motion/Aperture';
import { Tunnel } from './motion/Tunnel';
import { gsap } from './motion/gsap';
import { prefersReducedMotion } from './motion/prefers';
import { cubicBezier, menuHidden, nextPhase, settlePhase } from './motion/menu-math';
import type { MenuPhase } from './motion/menu-math';
import { MEDIA } from './media';
import type { PmcMediaId } from './media';
import { UMBRELLA_IDS, umbrellaName } from './capabilities';

/**
 * Every path a PMC link may point at. The two dynamic families are template
 * types; `PmcLink` resolves them to the typed `$id` / `$slug` routes, so there
 * is one place that knows the route params and no cast.
 */
export type PmcStaticTo =
  | '/rmh-pmc'
  | '/rmh-pmc/capabilities'
  | '/rmh-pmc/operations'
  | '/rmh-pmc/careers'
  | '/rmh-pmc/command'
  | '/rmh-pmc/contact';
export type PmcTo = PmcStaticTo | `/rmh-pmc/capabilities/${string}` | `/rmh-pmc/newsroom/${string}`;

type PmcLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
  to: PmcTo;
  search?: Record<string, string>;
  /** Fragment (no `#`), for a unit's card on an umbrella page. */
  hash?: string;
  ref?: Ref<HTMLAnchorElement>;
};

/** A `Link` for any `PmcTo`; dynamic paths become the matching `$param` route. */
export function PmcLink({ to, search, hash, ...rest }: PmcLinkProps) {
  const cap = /^\/rmh-pmc\/capabilities\/([^/]+)$/.exec(to);
  if (cap) return <Link to="/rmh-pmc/capabilities/$id" params={{ id: cap[1]! }} hash={hash} {...rest} />;
  const art = /^\/rmh-pmc\/newsroom\/([^/]+)$/.exec(to);
  if (art) return <Link to="/rmh-pmc/newsroom/$slug" params={{ slug: art[1]! }} {...rest} />;
  if (to === '/rmh-pmc/contact') return <Link to="/rmh-pmc/contact" search={search as { type?: string }} {...rest} />;
  // A hash lands in one frame: a smooth scroll past the particle chapters is cancelled when they go live and re-measure.
  return <Link to={to as PmcStaticTo} hash={hash} hashScrollIntoView={hash ? { behavior: 'instant' } : undefined} {...rest} />;
}

/** The five capability umbrellas, in brief order: derived from capabilities.ts, the one list. */
export const UMBRELLAS = UMBRELLA_IDS.map((id) => ({ id }));

function useNavItems(): { to: PmcStaticTo; label: string }[] {
  const { t } = useTranslation('c-rmh-pmc');
  return [
    { to: '/rmh-pmc/capabilities', label: t('nav-capabilities', { defaultValue: 'Capabilities' }) },
    { to: '/rmh-pmc/operations', label: t('nav-operations', { defaultValue: 'Operations' }) },
    { to: '/rmh-pmc/careers', label: t('nav-careers', { defaultValue: 'Careers' }) },
    { to: '/rmh-pmc/command', label: t('nav-command', { defaultValue: 'Command' }) },
  ];
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  // Articles keep their /rmh-pmc/newsroom/<slug> address, so they still mark Operations as current.
  if (to === '/rmh-pmc/operations' && pathname.startsWith('/rmh-pmc/newsroom/')) return 'page';
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/* ── controls ────────────────────────────────────────────────────────────── */

/** `ink` is the one filled button per view; `line` is the outline one. */
export function Cta({
  to,
  children,
  variant = 'ink',
  search,
  hash,
  onClick,
}: {
  to: PmcTo;
  children: ReactNode;
  variant?: 'ink' | 'line';
  search?: Record<string, string>;
  hash?: string;
  onClick?: () => void;
}) {
  const magnet = useMagnetic<HTMLAnchorElement>();
  return (
    <PmcLink ref={magnet} to={to} search={search} hash={hash} className={`cta cta-${variant}`} onClick={onClick}>
      <span className="cta-label">{children}</span>
    </PmcLink>
  );
}

/** A 1px rule between sections. */
export function SectionRule({ className = '' }: { className?: string }) {
  return <hr className={`rule ${className}`.trim()} />;
}

/**
 * The foot of a page: the closing line, then the call to action, on black. With scripts, WebGL and motion allowed
 * the band is a hyperspace tunnel that resolves into the copy (motion/Tunnel.tsx); otherwise it is just this text.
 * `line` is the closing line (`as` sets its element, `p` by default); `body` an optional lede under it;
 * `children` the call(s) to action. Every PMC page ends with one except Contact, articles and the status pages.
 */
export function ClosingBand({
  line,
  as: Line = 'p',
  body,
  tunnel = false,
  children,
}: {
  line: string;
  as?: 'p' | 'h2';
  body?: string;
  /** The hyperspace tunnel (250vh of scroll): the home page only, so other pages end without a long empty scroll. */
  tunnel?: boolean;
  children: ReactNode;
}) {
  const copy = (
    <>
      <Line className="t-section">{line}</Line>
      {body ? <p className="t-lede">{body}</p> : null}
      <div>{children}</div>
    </>
  );
  if (tunnel) return <Tunnel>{copy}</Tunnel>;
  return (
    <section className="closing">
      <div className="closing-copy wrap sec">{copy}</div>
    </section>
  );
}

/**
 * The opening frame of an interior page: footage, the title in display type and
 * one line under it. `redact` sets the title under the redaction bars.
 */
export function PageHero({
  media,
  title,
  line,
  redact = false,
}: {
  media: PmcMediaId;
  title: string;
  line?: ReactNode;
  redact?: boolean;
}) {
  return (
    <section className="phero" data-cursor="video">
      <Aperture fill>
        <BackgroundVideo media={media} priority dim={0.55} />
      </Aperture>
      <div className="phero-inner wrap">
        {redact ? <RedactReveal as="h1" className="t-display" text={title} /> : <Lines as="h1" className="t-display" text={title} />}
        {line ? <p className="t-lede">{line}</p> : null}
      </div>
    </section>
  );
}

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * A black panel that plays once per route change (450ms; 120ms fade under
 * reduced motion, in CSS). Nothing renders on first load, so server HTML and a
 * no-JS visit are never covered; it removes itself when the animation ends and
 * again on a timer, so it can never get stuck.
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
    const timer = window.setTimeout(() => setKey(0), 700);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return <div key={key} className="rmhp-wipe" aria-hidden="true" onAnimationEnd={() => setKey(0)} />;
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;
const MENU_CLIP_CLOSED = 'inset(0% 0% 100% 0%)';
const MENU_CLIP_OPEN = 'inset(0% 0% 0% 0%)';
const menuWipe = cubicBezier(0.77, 0, 0.18, 1);
/** The page's own hero poster for each menu link; the Contact and Back links have none. */
const MENU_PICS: Record<PmcStaticTo, PmcMediaId | undefined> = {
  '/rmh-pmc': undefined,
  '/rmh-pmc/capabilities': 'pg-capabilities',
  '/rmh-pmc/operations': 'pg-operations',
  '/rmh-pmc/careers': 'pg-careers',
  '/rmh-pmc/command': 'pg-command',
  '/rmh-pmc/contact': undefined,
};
const MENU_PICS_QUERY = '(min-width: 900px) and (pointer: fine)';

export function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  /** The button that opens the menu; focus returns to it when the menu closes. */
  toggleRef?: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rmh-pmc');
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);
  const [phase, setPhase] = useState<MenuPhase>(open ? 'open' : 'closed');
  const prevPhase = useRef<MenuPhase>(phase);
  const timeline = useRef<gsap.core.Timeline | null>(null);
  const ctx = useRef<gsap.Context | null>(null);
  const [everOpened, setEverOpened] = useState(open);
  const [wide, setWide] = useState(false);
  const [active, setActive] = useState(0);

  // The open prop drives the phase; reduced motion jumps straight to the end state.
  useIsoLayoutEffect(() => {
    setPhase((p) => nextPhase(p, open, prefersReducedMotion()));
    if (open) setEverOpened(true);
  }, [open]);

  // Pictures exist only on a wide, fine-pointer screen and only once the menu has opened.
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const mql = window.matchMedia(MENU_PICS_QUERY);
    const sync = () => setWide(mql.matches);
    sync();
    mql.addEventListener('change', sync);
    return () => mql.removeEventListener('change', sync);
  }, []);

  // The choreography. Each phase kills the last timeline and continues from the values in flight, so a fast
  // double toggle reverses smoothly; `open` and `closed` clear every inline style the tweens left behind.
  useIsoLayoutEffect(() => {
    const root = menu.current;
    if (!root) return;
    if (!ctx.current) ctx.current = gsap.context(() => {}, root);
    timeline.current?.kill();
    timeline.current = null;
    prevPhase.current = phase;
    const texts = Array.from(root.querySelectorAll<HTMLElement>('.menu-text'));
    const extras = Array.from(root.querySelectorAll<HTMLElement>('.menu-contact, .menu-back'));
    if (phase === 'open' || phase === 'closed') {
      gsap.set([root, ...texts, ...extras], { clearProps: 'clipPath,transform,opacity' });
      return;
    }
    ctx.current.add(() => {
      const fresh = !root.style.clipPath;
      const tl = gsap.timeline({ onComplete: () => setPhase((p) => settlePhase(p)) });
      timeline.current = tl;
      if (phase === 'opening') {
        if (fresh) {
          gsap.set(root, { clipPath: MENU_CLIP_CLOSED });
          gsap.set(texts, { yPercent: 110, opacity: 1 });
          gsap.set(extras, { y: 24, opacity: 0 });
        }
        tl.to(root, { clipPath: MENU_CLIP_OPEN, duration: 0.65, ease: menuWipe }, 0);
        tl.to(texts, { yPercent: 0, opacity: 1, duration: 0.8, ease: 'power4.out', stagger: 0.06 }, 0.15);
        tl.to(extras, { y: 0, opacity: 1, duration: 0.6, ease: 'power3.out', stagger: 0.06 }, 0.15 + 0.06 * texts.length + 0.3);
      } else {
        if (fresh) gsap.set(root, { clipPath: MENU_CLIP_OPEN });
        tl.to(texts, { yPercent: 30, opacity: 0, duration: 0.2, ease: 'power2.in' }, 0);
        tl.to(extras, { y: 12, opacity: 0, duration: 0.2, ease: 'power2.in' }, 0);
        tl.to(root, { clipPath: MENU_CLIP_CLOSED, duration: 0.45, ease: menuWipe }, 0);
      }
    });
  }, [phase]);

  useEffect(
    () => () => {
      timeline.current?.kill();
      ctx.current?.revert();
      ctx.current = null;
    },
    [],
  );

  // Focus moves into the menu, the page behind it is inert (so Tab cannot land
  // on content the overlay covers), and focus goes back to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rmhp-root main, .rmhp-root footer'));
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

  const pics = items.map((item) => MENU_PICS[item.to]);
  return (
    <div id="pmc-menu" ref={menu} className="menu" data-open={open ? 'true' : 'false'} data-phase={phase} hidden={menuHidden(phase, open)} inert={phase === 'closing'}>
      {everOpened && wide ? (
        <div className="menu-pics" aria-hidden="true">
          {pics.map((id, i) =>
            id ? <img key={id} className="menu-pic" src={MEDIA[id].poster} alt="" data-active={i === active ? 'true' : 'false'} decoding="async" /> : null,
          )}
        </div>
      ) : null}
      <nav className="menu-inner wrap" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
        {items.map((item, i) => (
          <Link
            key={item.to}
            to={item.to}
            className="t-display menu-link"
            aria-current={isCurrent(pathname, item.to)}
            onClick={onClose}
            onMouseEnter={() => setActive(i)}
            onFocus={() => setActive(i)}
          >
            <span className="menu-mask">
              <span className="menu-text">{item.label}</span>
            </span>
          </Link>
        ))}
        <Link to="/rmh-pmc/contact" className="t-heading menu-link menu-contact" onClick={onClose}>
          {t('request-briefing', { defaultValue: 'Request a briefing' })}
        </Link>
        <a href="/" className="t-heading menu-link menu-back" onClick={onClose}>{t('back-to-rmh-studios', { defaultValue: 'Back to RMH Studios' })}</a>
      </nav>
    </div>
  );
}

/** Transparent over the hero, solid `--p-black` after 80px; hides on scroll down, returns on scroll up. */
export function Nav() {
  const { t } = useTranslation('c-rmh-pmc');
  const magnet = useMagnetic<HTMLAnchorElement>();
  const items = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [solid, setSolid] = useState(false);
  const [hidden, setHidden] = useState(false);
  const [open, setOpen] = useState(false);
  const [swapped, setSwapped] = useState(false);
  const lastY = useRef(0);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  useEffect(() => {
    lastY.current = window.scrollY;
    const onScroll = () => {
      const y = window.scrollY;
      setSolid(y > 80);
      if (y > lastY.current + 4 && y > 160) setHidden(true);
      else if (y < lastY.current - 4) setHidden(false);
      lastY.current = y;
    };
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  useEffect(() => {
    if (open) setSwapped(true);
  }, [open]);

  // A route change closes the menu and brings the bar back.
  useEffect(() => {
    setOpen(false);
    setHidden(false);
  }, [pathname]);

  return (
    <>
      <header className="nav" data-solid={solid || open ? 'true' : 'false'} data-hidden={hidden && !open ? 'true' : 'false'}>
        <div className="nav-inner">
          <div className="nav-left">
            <a className="nav-back" href="/" aria-label={t('back-to-rmh-studios', { defaultValue: 'Back to RMH Studios' })}>
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
                <path d="M14.5 8h-12M7 3.5 2.5 8 7 12.5" />
              </svg>
              <span className="nav-back-label">{t('back-to-rmh-studios-label', { defaultValue: 'RMH Studios' })}</span>
            </a>
            <Link className="nav-brand t-heading" to="/rmh-pmc" aria-label={t('rmh-pmc-home', { defaultValue: 'RMH PMC home' })}>
              {t('brand-name', { defaultValue: 'RMH PMC' })}
            </Link>
          </div>
          <nav className="nav-links" aria-label={t('nav-primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <Link key={item.to} to={item.to} className="link-draw" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
          </nav>
          <div className="nav-right">
            <Link ref={magnet} className="cta cta-line nav-cta" to="/rmh-pmc/contact">
              <span className="cta-label">{t('request-briefing', { defaultValue: 'Request a briefing' })}</span>
            </Link>
            <button
              ref={toggle}
              type="button"
              className="nav-toggle"
              aria-expanded={open}
              aria-controls="pmc-menu"
              onClick={() => setOpen((o) => !o)}
            >
              <span key={open ? 'close' : 'menu'} className={swapped ? 'nav-toggle-label is-swap' : 'nav-toggle-label'}>
                {open ? t('close-menu', { defaultValue: 'Close' }) : t('open-menu-v2', { defaultValue: 'Menu' })}
              </span>
            </button>
          </div>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer ──────────────────────────────────────────────────────────────── */

// A fixed Latin logotype, so it is not translated; a translated company line that keeps it gets the lit glyphs.
const BRAND = 'RMH PMC';

/**
 * The company line, with the brand name's glyphs lighting sodium under a fine pointer (CSS only, no script).
 * Screen readers get the name as one word: the glyphs are hidden and a visually hidden copy stands in.
 */
function CompanyLine({ line }: { line: string }) {
  const at = line.lastIndexOf(BRAND);
  if (at < 0) return <>{line}</>;
  return (
    <>
      {line.slice(0, at)}
      <span className="footer-brand">
        <span aria-hidden="true">
          {Array.from(BRAND).map((ch, i) =>
            ch === ' ' ? ' ' : <span key={i} className="footer-brand-glyph">{ch}</span>,
          )}
        </span>
        <span className="footer-brand-sr">{BRAND}</span>
      </span>
      {line.slice(at + BRAND.length)}
    </>
  );
}

export function Footer() {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <footer className="footer">
      <div className="wrap">
        <p className="t-section footer-line">
          <CompanyLine line={t('company-line', { defaultValue: 'Peace through lethality. Order through strength. RMH PMC.' })} />
        </p>
        <div className="footer-cols">
          <div className="footer-col">
            <h2 className="t-small footer-h">{t('footer-capabilities-heading', { defaultValue: 'Capabilities' })}</h2>
            {UMBRELLAS.map((u) => (
              <PmcLink key={u.id} to={`/rmh-pmc/capabilities/${u.id}`} className="link-draw">
                {umbrellaName(t, u.id)}
              </PmcLink>
            ))}
          </div>
          <div className="footer-col">
            <h2 className="t-small footer-h">{t('footer-company-heading', { defaultValue: 'Company' })}</h2>
            <Link to="/rmh-pmc/operations" className="link-draw">{t('footer-operations', { defaultValue: 'Operations' })}</Link>
            <Link to="/rmh-pmc/careers" className="link-draw">{t('footer-careers', { defaultValue: 'Careers' })}</Link>
            <Link to="/rmh-pmc/command" className="link-draw">{t('footer-command', { defaultValue: 'Command' })}</Link>
            <Link to="/rmh-pmc/contact" className="link-draw">{t('footer-contact', { defaultValue: 'Contact' })}</Link>
          </div>
        </div>
        <div className="footer-bottom">
          <span className="t-small">{t('copyright-v2', { defaultValue: '© 2026 RMH PMC LLC. An RMH Studios company.' })}</span>
          <span className="t-small">{t('footer-fiction', { defaultValue: 'RMH PMC is a work of fiction.' })}</span>
          <a href="/" className="t-small link-draw footer-back">{t('back-to-rmh-studios', { defaultValue: 'Back to RMH Studios' })}</a>
        </div>
      </div>
    </footer>
  );
}
