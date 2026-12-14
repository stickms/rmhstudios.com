/**
 * The microsite's chrome: the bar across the top (wordmark, sections, the find field, the account), the phone menu,
 * the find sheet (type-ahead over the whole index, opened from the bar or with "/"), the page trail and the footer,
 * which names every source and carries the notices the sources' terms ask for.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { SOURCE_IDS, SOURCES } from '@/lib/rmh-research/scholar/sources';
import { CloseIcon, MenuIcon, SearchIcon } from './icons';
import { SECTION_OF, type PageKey } from './page-keys';
import { SearchBox } from './SearchBox';
import { RequiredCredits } from './SourceCredits';

type SectionId = 'search' | 'fields' | 'authors' | 'rindex' | 'library';

function useSections() {
  const { t } = useTranslation('c-rmh-research');
  return [
    { id: 'search' as const, to: '/rmh-research/search' as const, label: t('rr-nav-search', { defaultValue: 'Search' }), code: '01' },
    { id: 'fields' as const, to: '/rmh-research/fields' as const, label: t('rr-nav-fields', { defaultValue: 'Fields' }), code: '02' },
    {
      id: 'authors' as const,
      to: '/rmh-research/authors' as const,
      label: t('rr-nav-researchers', { defaultValue: 'Researchers' }),
      code: '03',
    },
    { id: 'rindex' as const, to: '/rmh-research/r-index' as const, label: t('rr-nav-r-index', { defaultValue: 'The r‑index' }), code: '04' },
    { id: 'library' as const, to: '/rmh-research/library' as const, label: t('rr-nav-library', { defaultValue: 'Library' }), code: '05' },
  ];
}

function Wordmark() {
  return (
    <Link to="/rmh-research" className="rr-brand" aria-label="RMH Research">
      <span className="rr-brand-mark" aria-hidden="true">
        R
      </span>
      <span className="rr-brand-name" aria-hidden="true">
        RMH <i>Research</i>
      </span>
    </Link>
  );
}

function Account() {
  const { t } = useTranslation('c-rmh-research');
  const { data: session } = useSession();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  if (!session) {
    return (
      <a className="rr-btn rr-btn--sm rr-btn--ink" href={`/login?callbackURL=${encodeURIComponent(pathname)}`}>
        {t('rr-sign-in', { defaultValue: 'Sign in' })}
      </a>
    );
  }
  const user = session.user as { name?: string | null; handle?: string | null };
  const name = user.name || user.handle || '';
  return (
    <a className="rr-account rr-account--in" href="/settings" title={name}>
      <span className="rr-account-avatar" aria-hidden="true">
        {name.slice(0, 1) || '·'}
      </span>
      <span className="rr-vh">{t('rr-account', { defaultValue: 'Your account' })}</span>
    </a>
  );
}

/** The find sheet: one field over the whole index, with type-ahead. */
function FindSheet({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation('c-rmh-research');
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLInputElement>('input')?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      prev?.focus?.();
    };
  }, [onClose]);
  return (
    <>
      <div className="rr-scrim" onClick={onClose} aria-hidden="true" />
      <div ref={ref} className="rr-sheet rr-find" role="dialog" aria-modal="true" aria-label={t('rr-find-title', { defaultValue: 'Find a paper or researcher' })}>
        <div className="rr-sheet-head">
          <p className="rr-label">{t('rr-find-title', { defaultValue: 'Find a paper or researcher' })}</p>
          <button type="button" className="rr-icon-btn" onClick={onClose} aria-label={t('rr-close', { defaultValue: 'Close' })}>
            <CloseIcon />
          </button>
        </div>
        <SearchBox compact onDone={onClose} />
      </div>
    </>
  );
}

/** The phone menu: the sections as tall rows, then the rest of the site. */
function Menu({ onClose, current }: { onClose: () => void; current: SectionId | undefined }) {
  const { t } = useTranslation('c-rmh-research');
  const sections = useSections();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLElement>('a, button')?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    const overflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      window.removeEventListener('keydown', onKey);
      document.body.style.overflow = overflow;
      prev?.focus?.();
    };
  }, [onClose]);
  return (
    <div ref={ref} className="rr-menu" id="rr-menu" role="dialog" aria-modal="true" aria-label={t('rr-menu', { defaultValue: 'Menu' })}>
      <div className="rr-wrap">
        <div className="rr-menu-head">
          <Wordmark />
          <button type="button" className="rr-icon-btn" onClick={onClose} aria-label={t('rr-close', { defaultValue: 'Close' })}>
            <CloseIcon />
          </button>
        </div>
        <nav className="rr-menu-rows" aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
          {sections.map((s) => (
            <Link key={s.id} to={s.to} className="rr-menu-row" onClick={onClose} aria-current={current === s.id ? 'page' : undefined}>
              <span className="rr-label">{s.code}</span>
              <span className="rr-menu-row-name">{s.label}</span>
              <span aria-hidden="true">→</span>
            </Link>
          ))}
          <Link to="/rmh-research/psychology" className="rr-menu-row" onClick={onClose}>
            <span className="rr-label">06</span>
            <span className="rr-menu-row-name">{t('rr-nav-psychology', { defaultValue: 'Psychology' })}</span>
            <span aria-hidden="true">→</span>
          </Link>
        </nav>
      </div>
    </div>
  );
}

export function Bar({ page }: { page: PageKey }) {
  const { t } = useTranslation('c-rmh-research');
  const sections = useSections();
  const current = SECTION_OF[page];
  const [menu, setMenu] = useState(false);
  const [find, setFind] = useState(false);
  const closeMenu = useCallback(() => setMenu(false), []);
  const closeFind = useCallback(() => setFind(false), []);

  // "/" opens the find sheet from anywhere that is not a text field.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== '/' || e.metaKey || e.ctrlKey || e.altKey) return;
      const el = e.target as HTMLElement | null;
      if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName))) return;
      e.preventDefault();
      setFind(true);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <header className="rr-bar">
      <div className="rr-wrap rr-bar-in">
        <Wordmark />
        <nav className="rr-nav" aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
          {sections.map((s) => (
            <Link key={s.id} to={s.to} className="rr-nav-link" aria-current={current === s.id ? 'page' : undefined}>
              {s.label}
            </Link>
          ))}
        </nav>
        {page !== 'home' && page !== 'search' ? (
          <button type="button" className="rr-bar-search" onClick={() => setFind(true)}>
            <SearchIcon />
            <span>{t('rr-find-short', { defaultValue: 'Find a paper or person' })}</span>
            <kbd className="rr-kbd">/</kbd>
          </button>
        ) : null}
        <button
          type="button"
          className="rr-icon-btn rr-find-toggle"
          onClick={() => setFind(true)}
          aria-label={t('rr-find-title', { defaultValue: 'Find a paper or researcher' })}
        >
          <SearchIcon />
        </button>
        <Account />
        <button
          type="button"
          className="rr-icon-btn rr-menu-toggle"
          onClick={() => setMenu(true)}
          aria-expanded={menu}
          aria-controls="rr-menu"
          aria-label={t('rr-menu-open', { defaultValue: 'Open the menu' })}
        >
          <MenuIcon />
        </button>
      </div>
      {menu ? <Menu onClose={closeMenu} current={current} /> : null}
      {find ? <FindSheet onClose={closeFind} /> : null}
    </header>
  );
}

export interface TrailStep {
  label: string;
  to?: '/rmh-research/search' | '/rmh-research/fields' | '/rmh-research/authors' | '/rmh-research/r-index';
}

/** Where a page sits: RMH Research / section / page. */
export function Trail({ steps }: { steps: readonly TrailStep[] }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <nav className="rr-crumbs" aria-label={t('breadcrumb-label', { defaultValue: 'Breadcrumb' })}>
      <ol>
        <li>
          <Link to="/rmh-research">RMH Research</Link>
        </li>
        {steps.map((s) => (
          <li key={s.label}>
            {s.to ? (
              <Link to={s.to}>{s.label}</Link>
            ) : (
              <span aria-current="page" className="rr-src">
                {s.label}
              </span>
            )}
          </li>
        ))}
      </ol>
    </nav>
  );
}

export function Foot() {
  const { t } = useTranslation('c-rmh-research');
  const sections = useSections();
  return (
    <footer className="rr-foot">
      <div className="rr-wrap rr-foot-in">
        <p className="rr-foot-mark" aria-hidden="true">
          RMH <i>Research</i>
        </p>
        <div className="rr-foot-cols">
          <div>
            <h2>{t('rr-foot-look', { defaultValue: 'Look up' })}</h2>
            <ul>
              {sections.map((s) => (
                <li key={s.id}>
                  <Link to={s.to}>{s.label}</Link>
                </li>
              ))}
            </ul>
          </div>
          <div>
            <h2>{t('rr-foot-read', { defaultValue: 'Read' })}</h2>
            <ul>
              <li>
                <Link to="/rmh-research/psychology">{t('rr-nav-psychology', { defaultValue: 'Psychology' })}</Link>
              </li>
              <li>
                <Link to="/rmh-research/reports/feature-leak">{t('rr-foot-leak', { defaultValue: 'The feature leak' })}</Link>
              </li>
              <li>
                <Link to="/rmh-research/reports/optimization">{t('rr-foot-speed', { defaultValue: 'Speed and optimization' })}</Link>
              </li>
            </ul>
          </div>
          <div>
            <h2>{t('rr-foot-sources', { defaultValue: 'Sources' })}</h2>
            <ul>
              {SOURCE_IDS.map((id) => (
                <li key={id}>
                  <a href={SOURCES[id].home} rel="noopener" target="_blank">
                    {SOURCES[id].name}
                  </a>
                </li>
              ))}
              <li>
                <Link to="/rmh-research/sources">{t('rr-foot-about-sources', { defaultValue: 'About the sources' })}</Link>
              </li>
            </ul>
          </div>
          <div>
            <h2>RMH Studios</h2>
            <ul>
              <li>
                <a href="/">{t('rr-foot-home', { defaultValue: 'RMH Studios home' })}</a>
              </li>
              <li>
                <a href="/ventures">{t('rr-foot-ventures', { defaultValue: 'Ventures' })}</a>
              </li>
            </ul>
          </div>
        </div>
        <div className="rr-foot-small">
          <div className="rr-foot-credits">
            <p>
              {t('rr-foot-data-2', {
                defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
              })}
            </p>
            {/* NCBI's notice and arXiv's sentence: the footer is on every page, so both hold site-wide. */}
            <RequiredCredits ncbi arxiv />
          </div>
          <span>© RMH Studios</span>
        </div>
      </div>
    </footer>
  );
}
