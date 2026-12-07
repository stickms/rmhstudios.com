/**
 * RMH Research — the academy's shared furniture (rmh-research.css).
 *
 * The chrome (`Nav` with its cabinet `MenuOverlay`, `Footer`, `PageWipe`), the
 * page head in its engraved cartouche, and the small typed pieces every page
 * draws the catalogue with: `PaperRow`, `AuthorNames`, `FieldChip`, `Stat`,
 * `Crumbs`. The pinned scene is `./motion/Scene`, re-exported here.
 *
 * Everything renders complete in server HTML; scripts only add behaviour.
 */
import { useCallback, useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { authorsOf, resonanceOf } from '@/lib/rmh-research/catalog';
import { getField } from '@/lib/rmh-research/fields';
import type { Author, FieldId, Paper } from '@/lib/rmh-research/types';
import { useFieldLabels } from './labels';
import { AcanthusRule, Cartouche, Endpaper, Seal } from './ornament';

export { cssVars, currentStep, Scene, SceneDots, Step, stepWindow } from './motion/Scene';
export { useFieldLabels };

export const BASE = '/rmh-research';

/* ── marks ───────────────────────────────────────────────────────────────── */

/** The academy's device: a result at the centre, and the rings of work that built on it. */
export function BrandMark() {
  return (
    <svg viewBox="0 0 32 32" fill="none" stroke="currentColor" strokeLinecap="round" aria-hidden="true">
      <circle cx="16" cy="16" r="14.5" strokeWidth="1.1" />
      <circle cx="16" cy="16" r="12" strokeWidth="0.6" />
      <ellipse cx="16" cy="16" rx="9" ry="3.4" strokeWidth="1" transform="rotate(-23.5 16 16)" />
      <ellipse cx="16" cy="16" rx="3.4" ry="9" strokeWidth="0.8" />
      <circle cx="16" cy="16" r="2.2" fill="currentColor" stroke="none" />
    </svg>
  );
}

/** An engraved pointing arrow; the sheet mirrors `.arw` in Arabic. */
export function Arrow() {
  return (
    <svg className="arw" viewBox="0 0 24 12" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" aria-hidden="true">
      <path d="M1 6 H21 M16 1.5 C17.5 4 19.5 5.4 22.5 6 C19.5 6.6 17.5 8 16 10.5" />
      <path d="M4 3.5 C3 4.5 3 7.5 4 8.5" strokeWidth="0.8" />
    </svg>
  );
}

/** Locale-aware whole-number formatting. */
export function useNumber(): (n: number) => string {
  const { i18n } = useTranslation('c-rmh-research');
  return (n) => n.toLocaleString(i18n.language);
}

/* ── catalogue pieces ────────────────────────────────────────────────────── */

/** A field's code on a small engraved label, linked to the field page unless `plain`. */
export function FieldChip({ field, plain = false }: { field: FieldId; plain?: boolean }) {
  const labels = useFieldLabels();
  const code = getField(field).code;
  if (plain) {
    return (
      <span className="chip" title={labels.name(field)}>
        {code}
      </span>
    );
  }
  return (
    <Link className="chip" to="/rmh-research/fields/$fieldId" params={{ fieldId: field }} title={labels.name(field)}>
      {code}
    </Link>
  );
}

/** A byline: each named author linked to their page, or the institutional byline. */
export function AuthorNames({ paper, authors, link = true }: { paper: Paper; authors?: readonly Author[]; link?: boolean }) {
  const list = authors ?? authorsOf(paper);
  if (list.length === 0) return <>{paper.byline ?? 'RMH Research'}</>;
  return (
    <>
      {list.map((a, i) => (
        <span key={a.id}>
          {link ? (
            <Link to="/rmh-research/authors/$authorId" params={{ authorId: a.id }}>
              {a.name}
            </Link>
          ) : (
            a.name
          )}
          {i < list.length - 1 ? ', ' : null}
        </span>
      ))}
    </>
  );
}

/** The link to a paper: its archive page, or the full page of a report. */
export function PaperLink({ paper, className, children }: { paper: Paper; className?: string; children: ReactNode }) {
  if (paper.kind === 'report' && paper.href) {
    return (
      <a className={className} href={paper.href}>
        {children}
      </a>
    );
  }
  return (
    <Link className={className} to="/rmh-research/paper/$paperId" params={{ paperId: paper.id }}>
      {children}
    </Link>
  );
}

/**
 * One archive entry, the way a learned society's index lists it: title,
 * byline, an optional two-line abstract, then field · venue · year · cited by ·
 * resonance. Render inside a `.rows` list; it draws its own rule.
 */
export function PaperRow({
  paper,
  abstract = false,
  field = true,
  as: Tag = 'li',
}: {
  paper: Paper;
  abstract?: boolean;
  field?: boolean;
  as?: 'li' | 'div' | 'article';
}) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const res = resonanceOf(paper.id);
  return (
    <Tag className="paper-row">
      <h3 className="paper-row-title">
        <PaperLink paper={paper}>{paper.title}</PaperLink>
      </h3>
      <p className="paper-row-by">
        <AuthorNames paper={paper} />
      </p>
      {abstract ? <p className="paper-row-abs">{paper.abstract}</p> : null}
      <p className="paper-row-meta meta">
        {field ? <FieldChip field={paper.field} /> : null}
        {paper.kind === 'report' ? <span className="chip">{t('kind-report', { defaultValue: 'Report' })}</span> : null}
        <span className="paper-row-venue">{paper.venue}</span>
        <span className="num">{paper.year}</span>
        <Link to="/rmh-research/paper/$paperId" params={{ paperId: paper.id }} hash="cited-by">
          {t('cited-by-count', { defaultValue: 'Cited by {{count}}', count: res.raw, formatted: n(res.raw) })}
        </Link>
        <span>
          {t('resonance-label', { defaultValue: 'Resonance' })} <b className="num">{n(res.score)}</b>
        </span>
      </p>
    </Tag>
  );
}

/** A figure in an engraved medallion over its label. Put several in a `.stats` grid. */
export function Stat({ value, label }: { value: ReactNode; label: ReactNode }) {
  return (
    <div className="stat">
      <span className="stat-v">{value}</span>
      <span className="stat-k">{label}</span>
    </div>
  );
}

/* ── page structure ──────────────────────────────────────────────────────── */

export interface Crumb {
  label: string;
  /** Omit for the current page. */
  to?: string;
}

export function Crumbs({ items }: { items: readonly Crumb[] }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <nav className="crumbs" aria-label={t('breadcrumb-label', { defaultValue: 'Breadcrumb' })}>
      <Link to="/rmh-research" activeOptions={{ exact: true }}>
        RMH Research
      </Link>
      {items.map((c) => (
        <span key={c.label} className="crumbs-item">
          <span aria-hidden="true" className="crumbs-sep">
            ❧
          </span>
          {c.to ? <a href={c.to}>{c.label}</a> : <span aria-current="page">{c.label}</span>}
        </span>
      ))}
    </nav>
  );
}

/**
 * The head of an interior page, set as a frontispiece: the breadcrumb, a small
 * kicker, one `h1` and a lede inside an engraved cartouche, then `children`
 * (actions or figures) beneath it.
 */
export function PageHead({
  crumbs,
  title,
  kicker,
  lede,
  children,
  className = '',
}: {
  crumbs: readonly Crumb[];
  title: ReactNode;
  kicker?: ReactNode;
  lede?: ReactNode;
  children?: ReactNode;
  className?: string;
}) {
  return (
    <header className={`pagehead ${className}`.trim()}>
      <div className="wrap">
        <Crumbs items={crumbs} />
        <Cartouche className="pagehead-frame" crest>
          {kicker ? <p className="kicker">{kicker}</p> : null}
          <h1 className="h1" data-rv="rise">
            {title}
          </h1>
          {lede ? <p className="lede">{lede}</p> : null}
        </Cartouche>
        {children ? <div className="pagehead-after">{children}</div> : null}
      </div>
    </header>
  );
}

/** A section header: a small-caps `.label`, an `h2`, an optional lede, and an optional action at the end. */
export function SecHead({ label, title, lede, action }: { label?: ReactNode; title: ReactNode; lede?: ReactNode; action?: ReactNode }) {
  return (
    <header className="sechead">
      {label ? <span className="label">{label}</span> : null}
      <div className="sechead-row">
        <h2 className="h2">{title}</h2>
        {action}
      </div>
      {lede ? <p className="lede">{lede}</p> : null}
    </header>
  );
}

export { AcanthusRule };

/* ── navigation ──────────────────────────────────────────────────────────── */

type NavTo =
  | '/rmh-research/fields'
  | '/rmh-research/archive'
  | '/rmh-research/authors'
  | '/rmh-research/r-index'
  | '/rmh-research/psychology';

function useNavItems() {
  const { t } = useTranslation('c-rmh-research');
  return {
    main: [
      { to: '/rmh-research/fields' as NavTo, label: t('nav-fields', { defaultValue: 'Fields' }) },
      { to: '/rmh-research/archive' as NavTo, label: t('nav-archive', { defaultValue: 'Archive' }) },
      { to: '/rmh-research/authors' as NavTo, label: t('nav-authors', { defaultValue: 'Authors' }) },
      { to: '/rmh-research/r-index' as NavTo, label: t('nav-r-index', { defaultValue: 'The r-index' }) },
    ],
    sections: [
      { section: 'cabinet', label: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }) },
      { section: 'academy', label: t('nav-academy', { defaultValue: 'The Academy' }) },
      { section: 'methods', label: t('nav-methods', { defaultValue: 'Methods & review' }) },
      { section: 'colophon', label: t('nav-colophon', { defaultValue: 'Colophon' }) },
    ],
  };
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/** A link to one of the academy's section pages (`/rmh-research/$section`). */
export function SectionLink({ section, className, children, onClick }: { section: string; className?: string; children: ReactNode; onClick?: () => void }) {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  return (
    <Link
      to="/rmh-research/$section"
      params={{ section }}
      className={className}
      onClick={onClick}
      aria-current={isCurrent(pathname, `/rmh-research/${section}`)}
    >
      {children}
    </Link>
  );
}

/**
 * The cabinet: a full-screen overlay of drawer fronts, one per page, each with
 * its brass pull. Focus moves in, the page behind is inert, Escape closes it
 * and focus returns to the toggle.
 */
export function MenuOverlay({ open, onClose, toggleRef }: { open: boolean; onClose: () => void; toggleRef?: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-rmh-research');
  const { main, sections } = useNavItems();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rmhr-root main, .rmhr-root .footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef?.current;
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
    <div id="rmhr-menu" ref={menu} className="menu" data-open={open ? 'true' : 'false'} hidden={!open}>
      <Endpaper className="menu-endpaper" seed={3} />
      <div className="menu-cabinet wrap">
        <nav className="menu-drawers" aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}>
          <Link to="/rmh-research" activeOptions={{ exact: true }} className="drawer" onClick={onClose}>
            <span className="drawer-label">{t('nav-home', { defaultValue: 'Frontispiece' })}</span>
            <i className="drawer-pull" aria-hidden="true" />
          </Link>
          {main.map((item) => (
            <Link key={item.to} to={item.to} className="drawer" aria-current={isCurrent(pathname, item.to)} onClick={onClose}>
              <span className="drawer-label">{item.label}</span>
              <i className="drawer-pull" aria-hidden="true" />
            </Link>
          ))}
          {sections.map((item) => (
            <SectionLink key={item.section} section={item.section} className="drawer" onClick={onClose}>
              <span className="drawer-label">{item.label}</span>
              <i className="drawer-pull" aria-hidden="true" />
            </SectionLink>
          ))}
          <Link to="/rmh-research/psychology" className="drawer" aria-current={isCurrent(pathname, '/rmh-research/psychology')} onClick={onClose}>
            <span className="drawer-label">{t('nav-psychology', { defaultValue: 'Psychology' })}</span>
            <i className="drawer-pull" aria-hidden="true" />
          </Link>
        </nav>
      </div>
    </div>
  );
}

/** The bar: transparent over the frontispiece, vellum once scrolled; hides on scroll down, returns on scroll up. */
export function Nav() {
  const { t } = useTranslation('c-rmh-research');
  const { main } = useNavItems();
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
      setSolid(y > 40);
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
      <header className="nav" data-solid={solid || open ? 'true' : 'false'} data-hidden={hidden && !open ? 'true' : 'false'}>
        <div className="nav-inner">
          <Link className="brand" to="/rmh-research" activeOptions={{ exact: true }} aria-label={t('home-label', { defaultValue: 'RMH Research home' })}>
            <BrandMark />
            <span className="brand-text">
              <span className="brand-name">RMH&nbsp;Research</span>
              <span className="brand-sub">{t('brand-sub', { defaultValue: 'An academy of the sciences' })}</span>
            </span>
          </Link>
          <nav className="nav-links" aria-label={t('nav-primary-label', { defaultValue: 'Primary' })}>
            {main.map((item) => (
              <Link key={item.to} to={item.to} className="nav-link" aria-current={isCurrent(pathname, item.to)}>
                {item.label}
              </Link>
            ))}
            <SectionLink section="cabinet" className="nav-link">
              {t('nav-cabinet-short', { defaultValue: 'Cabinet' })}
            </SectionLink>
          </nav>
          <button
            ref={toggle}
            type="button"
            className="nav-toggle"
            aria-expanded={open}
            aria-controls="rmhr-menu"
            onClick={() => setOpen((o) => !o)}
          >
            <span className="nav-toggle-pull" aria-hidden="true" />
            {open ? t('close-menu', { defaultValue: 'Close' }) : t('open-menu-v2', { defaultValue: 'Index' })}
          </button>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── page wipe ───────────────────────────────────────────────────────────── */

/**
 * A leaf of marbled endpaper turns across the screen once per route change
 * (520ms; a 120ms fade under reduced motion, in CSS). Nothing renders on first
 * load, so server HTML is never covered; it removes itself when the animation
 * ends and again on a timer, so it can never get stuck.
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
    const timer = window.setTimeout(() => setKey(0), 800);
    return () => window.clearTimeout(timer);
  }, [pathname]);

  if (key === 0) return null;
  return (
    <div key={key} className="rmhr-wipe" aria-hidden="true" onAnimationEnd={() => setKey(0)}>
      <Endpaper seed={11} />
    </div>
  );
}

/* ── footer ──────────────────────────────────────────────────────────────── */

export function Footer() {
  const { t } = useTranslation('c-rmh-research');
  const { main, sections } = useNavItems();
  return (
    <footer className="footer">
      <Endpaper className="footer-endpaper" />
      <div className="wrap footer-in">
        <div className="footer-top">
          <div className="footer-brand">
            <Seal label={t('seal-ring', { defaultValue: 'RMH RESEARCH · ACADEMIA SCIENTIARUM · QUO LONGIUS EO VERIUS · ' })} />
            <p className="footer-motto">{t('footer-motto', { defaultValue: 'Quo longius, eo verius.' })}</p>
            <p className="footer-motto-en">{t('footer-motto-en', { defaultValue: 'The further a result travels, the truer it has proved.' })}</p>
            <p className="footer-tagline">
              {t('footer-tagline', {
                defaultValue: 'The research institute of RMH Studios. Twelve fields, one archive, and one number for how far a result travelled.',
              })}
            </p>
          </div>
          <div className="footer-col">
            <h2 className="footer-h">{t('footer-research-heading', { defaultValue: 'Research' })}</h2>
            {main.map((item) => (
              <Link key={item.to} to={item.to}>
                {item.label}
              </Link>
            ))}
          </div>
          <div className="footer-col">
            <h2 className="footer-h">{t('footer-academy-heading', { defaultValue: 'The Academy' })}</h2>
            {sections.map((item) => (
              <SectionLink key={item.section} section={item.section}>
                {item.label}
              </SectionLink>
            ))}
          </div>
          <div className="footer-col">
            <h2 className="footer-h">{t('footer-reports-heading', { defaultValue: 'Sections and reports' })}</h2>
            <Link to="/rmh-research/psychology">{t('nav-psychology', { defaultValue: 'Psychology' })}</Link>
            <a href="/rmh-research/reports/optimization">{t('footer-report-optimization', { defaultValue: 'Speed & Optimization' })}</a>
            <a href="/rmh-research/reports/feature-leak">{t('footer-report-feature-leak', { defaultValue: 'Feature Leak' })}</a>
            <a href="/adaptive-intelligence">Adaptive Intelligence</a>
            <a href="/deeplink">RMH Deeplink</a>
          </div>
        </div>

        <AcanthusRule className="footer-rule" />

        <p className="notice">
          {t('footer-fiction-notice', {
            defaultValue:
              'RMH Research is part of the RMH Studios universe. The papers, authors, labs, journals and figures in this archive are illustrative fiction; no real person is named, and nothing here is scientific, medical or financial advice. The Psychology section is the exception: it credits real, published research and the people who did it.',
          })}
        </p>

        <div className="footer-bottom">
          <span className="meta">{t('footer-copyright', { defaultValue: '© 2026 RMH Research · An RMH Studios institute' })}</span>
          <a className="footer-back" href="/">
            <span aria-hidden="true">←</span> {t('back-to-rmh-studios-short', { defaultValue: 'RMH Studios' })}
          </a>
        </div>
      </div>
    </footer>
  );
}
