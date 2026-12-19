/**
 * The head, the corner and the foot of a held sheet (Layout.tsx, room.css, paper/paper.css). Every Research page but
 * home is a sheet of paper in the room; the room has no bar and no footer, so what those carried is printed on the
 * sheet. This file is in the layout's entry, so it stays small: the sheet's place among its neighbours is loaded
 * lazily (paper/StackNav.tsx).
 *
 *  - The head, one printed line: the section (a link to its place on the wall), the sheet's place among the leaves of
 *    the place it was opened from with Previous and Next, and the search field. No field on a results or researchers
 *    place, whose own sheet takes typing.
 *  - The corner: the folded corner stays with the reader down the page, leads back to the lobby, and steps aside
 *    while the page moves down (paper/corner.ts).
 *  - The foot: the first act again with the next and previous sheets, the sheets held lately, the six places with
 *    Light, Motion and the account, and the sources and the notices their terms ask for.
 */
import { lazy, Suspense, useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { Link, useRouter, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { AskField } from './paper/AskField';
import { CORNER_START, cornerStep } from './paper/corner';
import { useLately } from './paper/lately';
import { SECTION_OF, SECTIONS, type PageKey, type SectionId } from './page-keys';
import { RequiredCredits } from './SourceCredits';

const NS = 'c-rmh-research';
const StackNav = lazy(() => import('./paper/StackNav'));

/** Rendered once the page is in the browser: the stack is the place the room last hung, which the server never had. */
function Stack({ part }: { part: 'head' | 'foot' }) {
  const [on, setOn] = useState(false);
  useEffect(() => setOn(true), []);
  return on ? (
    <Suspense fallback={null}>
      <StackNav part={part} />
    </Suspense>
  ) : null;
}

/** Where each section's place hangs: the lobby holds the search sheet, the other five are places of their own. */
const SECTION_TO: Record<SectionId, string> = {
  search: '/rmh-research',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  reports: '/rmh-research/reports',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
};

/** The six sections in the order the lobby names them, each with its word and its place. */
export function useSections() {
  const { t } = useTranslation(NS);
  const label: Record<SectionId, string> = {
    search: t('rr-nav-search', { defaultValue: 'Search' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    register: t('pp-nav-register', { defaultValue: 'Researchers' }),
    reports: t('pp-nav-reports', { defaultValue: 'Reports' }),
    reader: t('pp-nav-reader', { defaultValue: 'Free to read' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
  };
  return SECTIONS.map((id) => ({ id, label: label[id], to: SECTION_TO[id] }));
}

/** The sheet's head. `page` is the page key; the head names the section it falls in. */
export function SheetHead({ page }: { page: PageKey }) {
  const { t } = useTranslation(NS);
  const sections = useSections();
  const section = SECTION_OF[page];
  const current = sections.find((s) => s.id === section);
  const [asking, setAsking] = useState(false);
  // The section's own index (Fields, Researchers) is titled with the section's name; the head says Home instead of
  // printing the same word again.
  const index = page === 'fields' || page === 'authors' || page === 'search';
  return (
    <header className="pp-head" data-rr-noprint="" data-asking={asking ? '' : undefined}>
      {current && !index ? (
        <Link to={current.to} activeOptions={{ exact: true }} className="pp-head-section">
          {current.label}
        </Link>
      ) : (
        <Link to="/rmh-research" activeOptions={{ exact: true }} className="pp-head-section">
          {index ? t('pp-sheet-home', { defaultValue: 'Home' }) : t('lk-crumb-home', { defaultValue: 'RMH Research' })}
        </Link>
      )}
      <Stack part="head" />
      {page === 'search' || page === 'authors' ? null : <AskField variant="head" onAsking={setAsking} />}
    </header>
  );
}

/** The folded corner: a second way back to the room, which stays in reach down a long page and steps aside going down. */
export function SheetCorner() {
  const { t } = useTranslation(NS);
  const ref = useRef<HTMLAnchorElement>(null);
  useEffect(() => {
    let state = { ...CORNER_START, last: window.scrollY };
    const onScroll = () => {
      const next = cornerStep(state, window.scrollY);
      if (next.away !== state.away) {
        if (next.away) ref.current?.setAttribute('data-away', '');
        else ref.current?.removeAttribute('data-away');
      }
      state = next;
    };
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);
  return (
    <Link ref={ref} to="/rmh-research" activeOptions={{ exact: true }} className="rr-paper-tab" data-rr-noprint="">
      <span className="pp-vh">{t('pp-sheet-home', { defaultValue: 'Home' })}</span>
    </Link>
  );
}

/**
 * Light (Day or Night) and Motion (Moving or Still) as words, the setting's word before its state. Both states are
 * written; the stylesheet shows the one the site's setting has on, so nothing here reads or writes either. Each links
 * to Settings, where the reader changes it.
 */
function Prefs() {
  const { t } = useTranslation(NS);
  const settings = t('rr-head-settings', { defaultValue: 'Settings' });
  return (
    <>
      <a className="pp-word" href="/settings/appearance">
        <span className="pp-vh">{settings}, </span>
        <span className="pp-word-k">{t('rr-head-light', { defaultValue: 'Light' })}&nbsp;</span>
        <span className="pp-word-state pp-when-day">{t('rr-head-day', { defaultValue: 'Day' })}</span>
        <span className="pp-word-state pp-when-night">{t('rr-head-night', { defaultValue: 'Night' })}</span>
      </a>
      <a className="pp-word" href="/settings/appearance">
        <span className="pp-vh">{settings}, </span>
        <span className="pp-word-k">{t('rr-head-motion', { defaultValue: 'Motion' })}&nbsp;</span>
        <span className="pp-word-state pp-when-moving">{t('rr-head-moving', { defaultValue: 'Moving' })}</span>
        <span className="pp-word-state pp-when-still">{t('rr-head-still', { defaultValue: 'Still' })}</span>
      </a>
    </>
  );
}

/** Sign in as a word, or Account once signed in. */
function Account() {
  const { t } = useTranslation(NS);
  const { data: session } = useSession();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  return session ? (
    <a className="pp-word" href="/settings">
      {t('rr-silo-account', { defaultValue: 'Account' })}
    </a>
  ) : (
    <a className="pp-word" href={`/login?callbackURL=${encodeURIComponent(pathname)}`}>
      {t('rr-sign-in', { defaultValue: 'Sign in' })}
    </a>
  );
}

/**
 * The sheet's foot. `page` marks the section; `first` is the page's first act again (or the page renders
 * `<FirstAct>`, paper/FirstAct.tsx, into `slotRef`'s element).
 */
export function SheetFoot({ page, first, slotRef }: { page?: PageKey; first?: ReactNode; slotRef?: (el: HTMLElement | null) => void }) {
  const { t } = useTranslation(NS);
  const sections = useSections();
  const lately = useLately();
  const here = useRouterState({ select: (s) => s.location.pathname });
  const router = useRouter();
  const current = page ? SECTION_OF[page] : undefined;
  const held = lately.filter((l) => l.href.split(/[?#]/)[0] !== here);
  const onward = useCallback((el: HTMLElement | null) => slotRef?.(el), [slotRef]);
  return (
    <footer className="pp-foot" data-rr-noprint="">
      <div className="pp-foot-block pp-foot-block--first">
        <div className="pp-foot-onward">
          <span ref={onward} className="pp-foot-first">
            {first}
          </span>
          <Stack part="foot" />
        </div>
      </div>
      {held.length ? (
        <nav className="pp-foot-block" aria-labelledby="pp-foot-lately">
          <h2 className="pp-foot-label" id="pp-foot-lately">
            {t('pp-silo-lately', { defaultValue: 'Lately' })}
          </h2>
          <ul className="pp-foot-list">
            {held.map((l) => (
              <li key={l.href}>
                <span>{l.kind}</span>
                <a
                  href={l.href}
                  onClick={(e) => {
                    // a plain click is the room's trip; a modified one is the browser's own
                    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
                    e.preventDefault();
                    void router.navigate({ href: l.href });
                  }}
                >
                  <bdi dir="auto">{l.title}</bdi>
                </a>
              </li>
            ))}
          </ul>
        </nav>
      ) : null}
      <div className="pp-foot-block">
        <h2 className="pp-foot-label" id="pp-foot-home">
          {t('pp-foot-home', { defaultValue: 'Home' })}
        </h2>
        <div>
          <nav aria-labelledby="pp-foot-home">
            <ul className="pp-foot-list pp-foot-sections">
              {sections.map((s) => (
                <li key={s.id}>
                  <Link to={s.to} activeOptions={{ exact: true }} aria-current={current === s.id ? 'page' : undefined}>
                    {s.label}
                  </Link>
                </li>
              ))}
            </ul>
          </nav>
          <div className="pp-foot-own">
            <Prefs />
            <Account />
            <a className="pp-word" href="/">
              {t('rr-silo-studio', { defaultValue: 'RMH Studios' })}
            </a>
          </div>
        </div>
      </div>
      <div className="pp-foot-block">
        <h2 className="pp-foot-label">{t('rr-foot-sources', { defaultValue: 'Sources' })}</h2>
        <div className="pp-foot-sources">
          <p>
            {t('rr-foot-data-2', {
              defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
            })}
          </p>
          {/* NCBI's notice and arXiv's sentence: the foot is on every held sheet, so both hold on every page. */}
          <RequiredCredits ncbi arxiv />
          <div className="pp-foot-small">
            <Link to="/rmh-research/sources">{t('pp-foot-sources-credits', { defaultValue: 'Sources and credits' })}</Link>
            <span>© RMH Studios</span>
          </div>
        </div>
      </div>
    </footer>
  );
}
