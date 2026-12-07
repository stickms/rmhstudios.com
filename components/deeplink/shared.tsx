/**
 * RMH Deeplink's furniture: links, the nav bar with its menu, the footer, page heroes, citations and section heads.
 * Everything renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { AnchorHTMLAttributes, ReactNode, RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { CapabilityId, DeeplinkPage, RegionId } from '@/lib/deeplink/site';
import { citation, shortCite } from './data/citations';
import type { CitationId } from './data/citations';
import { Astrolabe, Cartouche, GiltRule, Rosette } from './ornament';

export type DlTo =
  | '/deeplink'
  | `/deeplink/${DeeplinkPage}`
  | `/deeplink/capabilities/${CapabilityId}`
  | `/deeplink/atlas/${RegionId}`;

type DlLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & { to: DlTo; hash?: string };

/** A router `Link` for any Deeplink path; the parameterised ones become their `$param` route. */
export function DlLink({ to, hash, ...rest }: DlLinkProps) {
  const cap = /^\/deeplink\/capabilities\/([^/]+)$/.exec(to);
  if (cap) return <Link to="/deeplink/capabilities/$id" params={{ id: cap[1]! }} hash={hash} {...rest} />;
  const reg = /^\/deeplink\/atlas\/([^/]+)$/.exec(to);
  if (reg) return <Link to="/deeplink/atlas/$region" params={{ region: reg[1]! }} hash={hash} {...rest} />;
  const page = /^\/deeplink\/([^/]+)$/.exec(to);
  if (page) return <Link to="/deeplink/$page" params={{ page: page[1]! }} hash={hash} {...rest} />;
  return <Link to="/deeplink" hash={hash} {...rest} />;
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

function useNav(): { to: DlTo; label: string; primary: boolean }[] {
  const { t } = useTranslation('c-deeplink');
  return [
    { to: '/deeplink/co-scientist', label: t('nav.co-scientist', { defaultValue: 'The co-scientist' }), primary: true },
    { to: '/deeplink/capabilities', label: t('nav.capabilities', { defaultValue: 'Capabilities' }), primary: true },
    { to: '/deeplink/atlas', label: t('nav.atlas', { defaultValue: 'Atlas' }), primary: true },
    { to: '/deeplink/instrument', label: t('nav.instrument', { defaultValue: 'Instrument' }), primary: true },
    { to: '/deeplink/methods', label: t('nav.methods', { defaultValue: 'Methods' }), primary: true },
    { to: '/deeplink/open-problems', label: t('nav.open-problems', { defaultValue: 'Open problems' }), primary: false },
    { to: '/deeplink/bibliography', label: t('nav.bibliography', { defaultValue: 'Bibliography' }), primary: false },
    { to: '/deeplink/glossary', label: t('nav.glossary', { defaultValue: 'Glossary' }), primary: false },
    { to: '/deeplink/ethics', label: t('nav.ethics', { defaultValue: 'Ethics and neuro-rights' }), primary: false },
    { to: '/deeplink/charter', label: t('nav.charter', { defaultValue: 'Charter' }), primary: false },
  ];
}

/* ── nav and menu ────────────────────────────────────────────────────────── */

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

  return (
    <div id="dl-menu" ref={menu} className="dl-menu" hidden={!open}>
      <Astrolabe className="dl-menu-astrolabe" />
      <nav className="dl-menu-inner" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
        <DlLink to="/deeplink" className="dl-menu-link" aria-current={pathname === '/deeplink' ? 'page' : undefined} onClick={onClose}>
          {t('nav.home', { defaultValue: 'Frontispiece' })}
        </DlLink>
        {items.map((item) => (
          <DlLink key={item.to} to={item.to} className="dl-menu-link" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
            {item.label}
          </DlLink>
        ))}
        <a href="/" className="dl-menu-back" onClick={onClose}>
          {t('nav.back', { defaultValue: '← RMH Studios' })}
        </a>
      </nav>
    </div>
  );
}

/** The bar: transparent over the frontispiece, a lapis band once the page scrolls. */
export function Nav() {
  const { t } = useTranslation('c-deeplink');
  const items = useNav().filter((i) => i.primary);
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [solid, setSolid] = useState(false);
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);

  useEffect(() => {
    const onScroll = () => setSolid(window.scrollY > 40);
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);
  useEffect(() => setOpen(false), [pathname]);

  return (
    <>
      <header className="dl-nav" data-solid={solid || open ? 'true' : 'false'}>
        <div className="dl-nav-inner">
          <DlLink to="/deeplink" className="dl-brand" aria-label={t('nav.brand-home', { defaultValue: 'RMH Deeplink, front page' })}>
            <Rosette className="dl-brand-mark" />
            <span className="dl-brand-name">
              <span className="dl-sc">{t('brand.rmh', { defaultValue: 'RMH' })}</span>{' '}
              {t('brand.deeplink', { defaultValue: 'Deeplink' })}
            </span>
          </DlLink>
          <nav className="dl-nav-links" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
            {items.map((item) => (
              <DlLink key={item.to} to={item.to} className="dl-nav-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </DlLink>
            ))}
          </nav>
          <button
            ref={toggle}
            type="button"
            className="dl-nav-toggle"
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

/* ── footer ──────────────────────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-deeplink');
  const items = useNav();
  return (
    <footer className="dl-footer">
      <GiltRule />
      <div className="dl-wrap dl-footer-grid">
        <div className="dl-footer-motto">
          <p className="dl-footer-line">{t('footer.line', { defaultValue: 'The future is neural. The error bars are ours.' })}</p>
          <p className="dl-footer-note">
            {t('footer.fiction', {
              defaultValue:
                'RMH Deeplink is fictional: a co-scientist that does not exist, described as a research programme. The literature it cites is real; check every reference against the original.',
            })}
          </p>
        </div>
        <nav className="dl-footer-links" aria-label={t('footer.nav-label', { defaultValue: 'All pages' })}>
          {items.map((item) => (
            <DlLink key={item.to} to={item.to}>
              {item.label}
            </DlLink>
          ))}
        </nav>
      </div>
      <div className="dl-wrap dl-footer-bottom">
        <span>{t('footer.copyright', { defaultValue: '© 2026 RMH Deeplink. An RMH Studios venture.' })}</span>
        <span>{t('footer.no-medical', { defaultValue: 'Nothing on this site is medical advice.' })}</span>
        <a href="/">{t('nav.back', { defaultValue: '← RMH Studios' })}</a>
      </div>
    </footer>
  );
}

/* ── page furniture ──────────────────────────────────────────────────────── */

/** The opening of an interior page: a plate number, a title in a cartouche, and a lede. */
export function PageHero({ plate, label, title, lede }: { plate: string; label: string; title: string; lede?: ReactNode }) {
  return (
    <header className="dl-phero">
      <Astrolabe className="dl-phero-astrolabe" />
      <div className="dl-wrap dl-phero-inner">
        <p className="dl-sc dl-phero-plate">{plate}</p>
        <Cartouche as="h1" label={label}>
          {title}
        </Cartouche>
        {lede ? <p className="dl-lede dl-phero-lede">{lede}</p> : null}
      </div>
    </header>
  );
}

/** A numbered section head on the page's spine. */
export function SectionHead({ id, label, title }: { id?: string; label: string; title: string }) {
  return (
    <div className="dl-shead dl-rise">
      <span className="dl-sc dl-shead-label">{label}</span>
      <h2 id={id} className="dl-shead-title">
        {title}
      </h2>
      <GiltRule className="dl-shead-rule" />
    </div>
  );
}

/** An inline citation: "Gilja et al. 2012", linking to its bibliography entry, with the full reference as a title. */
export function Cite({ id }: { id: CitationId }) {
  const c = citation(id);
  return (
    <DlLink to="/deeplink/bibliography" hash={c.id} className="dl-cite" title={`${c.authors} (${c.year}). ${c.title}. ${c.venue}.`}>
      {shortCite(id)}
    </DlLink>
  );
}

/** A list of references in full, for the foot of a plate. */
export function References({ ids, title }: { ids: readonly CitationId[]; title: string }) {
  return (
    <aside className="dl-refs">
      <h3 className="dl-sc dl-refs-title">{title}</h3>
      <ol className="dl-refs-list">
        {ids.map((id) => {
          const c = citation(id);
          return (
            <li key={id}>
              <span className="dl-ref-authors">{c.authors}</span> ({c.year}). <cite>{c.title}</cite>.{' '}
              <span className="dl-ref-venue">{c.venue}</span>
              {c.where ? ` ${c.where}` : ''}.
            </li>
          );
        })}
      </ol>
    </aside>
  );
}

/** A labelled pair of links to go on at the foot of a page. */
export function NextPlates({ links }: { links: { to: DlTo; label: string; line: string }[] }) {
  const { t } = useTranslation('c-deeplink');
  return (
    <nav className="dl-next dl-wrap" aria-label={t('next.label', { defaultValue: 'Where to go next' })}>
      {links.map((l) => (
        <DlLink key={l.to} to={l.to} className="dl-next-card dl-rise">
          <span className="dl-next-label">{l.label}</span>
          <span className="dl-next-line">{l.line}</span>
        </DlLink>
      ))}
    </nav>
  );
}
