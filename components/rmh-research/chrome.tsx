/**
 * The microsite's chrome (Concept-script, FINAL.md section 7): the running head, the phone Index sheet, the find
 * sheet ("/" from anywhere), the "Falls under" path, the old trail (kept for the pages phase B rebuilds), the phone
 * dock and the colophon, which names every source and carries the notices the sources' terms ask for.
 *
 * The running head is the ⊢ logo with "RMH Research", the six sections as words (no numbered codes), the site's
 * Light and Motion settings as words, and Sign in. The current section is weight 620 with a 2px underline and
 * `aria-current="page"`, never colour alone. Light and Motion follow the site's appearance settings
 * (`html.style-graphite`, the Still setting): the words say which is on, by CSS alone so the server and the browser
 * agree, and they link to Settings, which owns them. The head keeps no second copy of either.
 */
import { Children, createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { SOURCE_IDS, SOURCES } from '@/lib/rmh-research/scholar/sources';
import { CloseIcon } from './icons';
import { kilobytes, latestReads, useColophonReads, usePageCost } from './colophon';
import { formatFigure, formatReadTime } from './notation';
import { SECTION_OF, SECTIONS, type PageKey, type SectionId } from './page-keys';
import { Composer } from './Composer';
import { RequiredCredits } from './SourceCredits';

const NS = 'c-rmh-research';

const SECTION_TO = {
  search: '/rmh-research/search',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  rindex: '/rmh-research/r-index',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
} as const satisfies Record<SectionId, string>;

function useSections() {
  const { t } = useTranslation(NS);
  const label: Record<SectionId, string> = {
    search: t('rr-nav-search', { defaultValue: 'Search' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    register: t('rr-nav-register', { defaultValue: 'Register' }),
    rindex: t('rr-nav-rindex', { defaultValue: 'r-index' }),
    reader: t('rr-nav-reader', { defaultValue: 'Reader' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
  };
  return SECTIONS.map((id) => ({ id, to: SECTION_TO[id], label: label[id] }));
}

/** The ⊢ logo: a 4px judgement bar and a 2px content stroke, drawn, then the name. */
function Logo({ onClick }: { onClick?: () => void }) {
  return (
    <Link to="/rmh-research" className="rr-brand" onClick={onClick}>
      <span className="rr-brand-mark" aria-hidden="true" />
      <span className="rr-brand-name">RMH Research</span>
    </Link>
  );
}

/**
 * Light (Day or Night) and Motion (Moving or Still) as words. Both states are written; the stylesheet shows the one
 * the site's setting has on (`html.style-graphite`, the Still setting), so nothing here reads or writes either. Each
 * links to Settings, where the reader changes it. `boxed` is the Index sheet's form, with the word for the setting
 * shown before its state.
 */
function Prefs({ boxed, onClick }: { boxed?: boolean; onClick?: () => void }) {
  const { t } = useTranslation(NS);
  const settings = t('rr-head-settings', { defaultValue: 'Settings' });
  return (
    <>
      <a className={boxed ? 'rr-word rr-word--box' : 'rr-word rr-head-pref'} href="/settings/appearance" onClick={onClick}>
        <span className="rr-vh">{settings}, </span>
        <span className={boxed ? 'rr-word-k' : 'rr-word-k rr-vh'}>{t('rr-head-light', { defaultValue: 'Light' })} </span>
        <span className="rr-word-state rr-when-day">{t('rr-head-day', { defaultValue: 'Day' })}</span>
        <span className="rr-word-state rr-when-night">{t('rr-head-night', { defaultValue: 'Night' })}</span>
      </a>
      <a className={boxed ? 'rr-word rr-word--box' : 'rr-word rr-head-pref'} href="/settings/appearance" onClick={onClick}>
        <span className="rr-vh">{settings}, </span>
        <span className={boxed ? 'rr-word-k' : 'rr-word-k rr-vh'}>{t('rr-head-motion', { defaultValue: 'Motion' })} </span>
        <span className="rr-word-state rr-when-moving">{t('rr-head-moving', { defaultValue: 'Moving' })}</span>
        <span className="rr-word-state rr-when-still">{t('rr-head-still', { defaultValue: 'Still' })}</span>
      </a>
    </>
  );
}

/** Sign in as a word, or the account's initial once signed in. */
function Account() {
  const { t } = useTranslation(NS);
  const { data: session } = useSession();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  if (!session) {
    return (
      <a className="rr-word" href={`/login?callbackURL=${encodeURIComponent(pathname)}`}>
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

/**
 * The find sheet: one field over the whole index, with type-ahead, opened with "/" from anywhere that is not a text
 * field. Phase B turns it into the composer sheet; until then it is the search box every page already has.
 */
function FindSheet({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation(NS);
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
  const title = t('rr-find-title', { defaultValue: 'Find a paper or researcher' });
  return (
    <>
      <div className="rr-scrim" onClick={onClose} aria-hidden="true" />
      <div ref={ref} className="rr-sheet rr-find" role="dialog" aria-modal="true" aria-label={title}>
        <div className="rr-sheet-head">
          <p className="rr-find-title">
            <span className="rr-tee rr-tee--sm" aria-hidden="true" />
            {title}
          </p>
          <button type="button" className="rr-icon-btn" onClick={onClose} aria-label={t('rr-close', { defaultValue: 'Close' })}>
            <CloseIcon />
          </button>
        </div>
        <Composer compact onDone={onClose} />
      </div>
    </>
  );
}

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * The phone Index: a sheet under the head with the six sections, the find field and the two settings words. While it
 * is open everything outside the head is inert, so focus stays in the head and its sheet; Escape closes it and gives
 * focus back to Index. It closes itself when the window grows past the phone layout.
 */
function IndexSheet({
  onClose,
  current,
  head,
  opener,
}: {
  onClose: () => void;
  current: SectionId | undefined;
  head: RefObject<HTMLElement | null>;
  opener: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation(NS);
  const sections = useSections();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const header = head.current;
    const back = opener.current;
    ref.current?.querySelector<HTMLElement>('a, button')?.focus();
    const outside = header?.parentElement ? [...header.parentElement.children].filter((el): el is HTMLElement => el !== header && el instanceof HTMLElement) : [];
    const wasInert = outside.map((el) => el.inert);
    for (const el of outside) el.inert = true;
    const overflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
        return;
      }
      if (e.key !== 'Tab' || !header) return;
      const items = [...header.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.offsetParent !== null || el === document.activeElement);
      if (!items.length) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    window.addEventListener('keydown', onKey);
    const wide = window.matchMedia('(min-width: 1000px)');
    const onWide = () => {
      if (wide.matches) onClose();
    };
    wide.addEventListener('change', onWide);
    return () => {
      window.removeEventListener('keydown', onKey);
      wide.removeEventListener('change', onWide);
      outside.forEach((el, i) => {
        el.inert = wasInert[i];
      });
      document.body.style.overflow = overflow;
      back?.focus?.();
    };
  }, [onClose, head, opener]);
  return (
    <div ref={ref} className="rr-index" id="rr-index" role="dialog" aria-label={t('rr-index', { defaultValue: 'Index' })}>
      <nav aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
        <ul className="rr-index-rows">
          {sections.map((s) => (
            <li key={s.id}>
              <Link to={s.to} className="rr-index-row" onClick={onClose} aria-current={current === s.id ? 'page' : undefined}>
                {s.label}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
      <div className="rr-index-find">
        <Composer compact onDone={onClose} />
      </div>
      <div className="rr-index-prefs">
        <Prefs boxed onClick={onClose} />
      </div>
    </div>
  );
}

/** The running head. `page` is the page key; the head lights the section it falls in. */
export function Bar({ page }: { page: PageKey }) {
  const { t } = useTranslation(NS);
  const sections = useSections();
  const current = SECTION_OF[page];
  const [index, setIndex] = useState(false);
  const [find, setFind] = useState(false);
  const head = useRef<HTMLElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const closeIndex = useCallback(() => setIndex(false), []);
  const closeFind = useCallback(() => setFind(false), []);

  // "/" opens the find sheet from anywhere that is not a text field.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== '/' || e.metaKey || e.ctrlKey || e.altKey) return;
      const el = e.target as HTMLElement | null;
      if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName))) return;
      e.preventDefault();
      setIndex(false);
      setFind(true);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <header ref={head} className="rr-bar" data-index-open={index ? 'true' : undefined}>
      <div className="rr-wrap rr-bar-in">
        <Logo onClick={closeIndex} />
        <nav className="rr-nav" aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
          {sections.map((s) => (
            <Link key={s.id} to={s.to} className="rr-nav-link" aria-current={current === s.id ? 'page' : undefined}>
              {s.label}
            </Link>
          ))}
        </nav>
        {/* E6: the page's judgement, once its heading has passed under the head (effects.ts fills it). */}
        <p className="rr-fx-judge" aria-hidden="true" />
        <div className="rr-bar-tools">
          <button
            ref={opener}
            type="button"
            className="rr-word rr-index-toggle"
            onClick={() => setIndex((open) => !open)}
            aria-expanded={index}
            aria-controls="rr-index"
          >
            {t('rr-index', { defaultValue: 'Index' })}
          </button>
          <Prefs />
          <Account />
        </div>
      </div>
      {/* E2: the reading stroke; its section ticks are placed by effects.ts. */}
      <span className="rr-fx-read" aria-hidden="true">
        <i />
      </span>
      {index ? <IndexSheet onClose={closeIndex} current={current} head={head} opener={opener} /> : null}
      {find ? <FindSheet onClose={closeFind} /> : null}
    </header>
  );
}

// ── where a page sits ────────────────────────────────────────────────────

/**
 * The "Falls under" path: the concepts an object falls under (field, subfield, topic), from a small tee, each joined
 * to the next by an 18px stroke. Children are the links, in order; the stylesheet draws the strokes between them. A
 * real list, so a screen reader hears how many steps there are.
 */
export function FallsUnder({ children, label }: { children: ReactNode; label?: string }) {
  const { t } = useTranslation(NS);
  const steps = Children.toArray(children);
  if (!steps.length) return null;
  return (
    <nav className="rr-under" aria-label={label ?? t('rr-under-label', { defaultValue: 'Concepts it falls under' })}>
      <span className="rr-tee rr-tee--sm" aria-hidden="true" />
      <ol>
        {steps.map((step, i) => (
          <li key={i}>{step}</li>
        ))}
      </ol>
    </nav>
  );
}

export interface TrailStep {
  label: string;
  to?: '/rmh-research/search' | '/rmh-research/fields' | '/rmh-research/authors' | '/rmh-research/r-index';
}

/**
 * Where a page sits: RMH Research / section / page. Kept for the pages phase B has not rebuilt yet; rebuilt pages
 * use the kind line and `FallsUnder` instead (FINAL.md section 7).
 */
export function Trail({ steps }: { steps: readonly TrailStep[] }) {
  const { t } = useTranslation(NS);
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

// ── the phone dock ───────────────────────────────────────────────────────

const DockSlot = createContext<HTMLElement | null>(null);

/** The layout's dock slot: renders the page and, after it, the element a page's `Dock` is drawn into. */
export function DockHost({ children }: { children: ReactNode }) {
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  return (
    <DockSlot.Provider value={slot}>
      {children}
      <div ref={setSlot} className="rr-dock-slot" data-rr-noprint="" />
    </DockSlot.Provider>
  );
}

/**
 * The phone dock (FINAL.md section 6): up to three actions (Read, Cite, Keep on an object page), 54px tall, held at
 * the bottom of the screen above the safe area. The page decides when it is `shown` (its inline actions have left
 * the screen); hidden, the dock slides away and leaves the focus order. Phones only; nothing is drawn on the server.
 */
export function Dock({ shown, label, children }: { shown: boolean; label: string; children: ReactNode }) {
  const slot = useContext(DockSlot);
  if (!slot) return null;
  return createPortal(
    <nav className="rr-dock" aria-label={label} data-shown={shown ? 'true' : 'false'}>
      {children}
    </nav>,
    slot,
  );
}

// ── the colophon ─────────────────────────────────────────────────────────

/**
 * The colophon, under a 4px ink rule: the sources the site reads, with what this page read and when; the pages to
 * read; the notation and the faces; and what this page cost this browser, as measured (colophon.tsx).
 */
export function Foot() {
  const { t, i18n } = useTranslation(NS);
  const cost = usePageCost();
  const reads = latestReads(useColophonReads());
  const n = (v: number) => formatFigure(v, i18n.language);
  return (
    <footer className="rr-foot">
      <div className="rr-wrap rr-foot-in">
        <div className="rr-foot-cols">
          <section aria-labelledby="rr-colo-h-sources">
            <h2 id="rr-colo-h-sources">{t('rr-foot-sources', { defaultValue: 'Sources' })}</h2>
            <ul className="rr-foot-sources">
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
            {reads.map((r) => {
              const at = formatReadTime(r.readAt, i18n.language);
              return at ? (
                <p key={r.source} className="rr-foot-read">
                  {t('rr-colo-read', { defaultValue: 'Read from {{source}}, {{at}}.', source: r.source, at })}
                </p>
              ) : null;
            })}
          </section>
          <section aria-labelledby="rr-colo-h-read">
            <h2 id="rr-colo-h-read">{t('rr-foot-read', { defaultValue: 'Read' })}</h2>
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
          </section>
          <section aria-labelledby="rr-colo-h-notation">
            <h2 id="rr-colo-h-notation">{t('rr-colo-notation-h', { defaultValue: 'Notation' })}</h2>
            <p>
              {t('rr-colo-notation', {
                defaultValue:
                  'After Gottlob Frege, Begriffsschrift (1879). A bar marks what a source states, a stroke carries the content, a branch hangs a condition and a tick means not.',
              })}
            </p>
          </section>
          <section aria-labelledby="rr-colo-h-faces">
            <h2 id="rr-colo-h-faces">{t('rr-colo-faces-h', { defaultValue: 'Faces' })}</h2>
            <p>
              {t('rr-colo-faces', {
                defaultValue: 'Literata, the Computer Modern faces from KaTeX and Noto Naskh Arabic, each under the SIL Open Font License.',
              })}
            </p>
            <p>
              <Link to="/rmh-research/credits">{t('rr-foot-credits-link', { defaultValue: 'Credits for the plates, faces and code' })}</Link>
            </p>
          </section>
          <section aria-labelledby="rr-colo-h-page">
            <h2 id="rr-colo-h-page">{t('rr-colo-page-h', { defaultValue: 'This page' })}</h2>
            {cost ? (
              <dl className="rr-foot-cost">
                <div>
                  <dt>{t('rr-colo-requests', { defaultValue: 'requests' })}</dt>
                  <dd>{n(cost.requests)}</dd>
                </div>
                <div>
                  <dt>{t('rr-colo-network', { defaultValue: 'over the network' })}</dt>
                  <dd>{t('rr-colo-kb', { defaultValue: '{{kb}} KB', kb: n(kilobytes(cost.bytes)) })}</dd>
                </div>
                <div>
                  <dt>{t('rr-colo-fonts', { defaultValue: 'font files' })}</dt>
                  <dd>
                    {t('rr-colo-fonts-v', {
                      defaultValue: '{{n}} ({{kb}} KB)',
                      n: n(cost.fonts),
                      kb: n(kilobytes(cost.fontBytes)),
                    })}
                  </dd>
                </div>
                <div>
                  <dt>{t('rr-colo-images', { defaultValue: 'images' })}</dt>
                  <dd>{n(cost.images)}</dd>
                </div>
              </dl>
            ) : null}
            <p>{t('rr-colo-loop', { defaultValue: 'No frame loop at rest.' })}</p>
          </section>
        </div>
        <div className="rr-foot-small">
          <div className="rr-foot-credits">
            <p>
              {t('rr-foot-data-2', {
                defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
              })}
            </p>
            {/* NCBI's notice and arXiv's sentence: the colophon is on every page, so both hold site-wide. */}
            <RequiredCredits ncbi arxiv />
          </div>
          <span>
            <a href="/">{t('rr-foot-home', { defaultValue: 'RMH Studios home' })}</a>
            <span aria-hidden="true"> · </span>
            <a href="/ventures">{t('rr-foot-ventures', { defaultValue: 'Ventures' })}</a>
          </span>
          <span>© RMH Studios</span>
        </div>
      </div>
    </footer>
  );
}
