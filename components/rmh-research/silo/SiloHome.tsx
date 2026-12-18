/**
 * /rmh-research, the home route: the room as a document. The room itself is drawn by the scene the layout keeps
 * (RoomHost.tsx, Room.tsx); this file is the same six sections, their record sheets, the blank sheet that takes the
 * search, the row of six secondary pages, the painted words and the sources' notices, as headings, links and one
 * field.
 *
 * The server sends this document, and it is what a reader with no script, no WebGL, WebGL drawn in software, a weak
 * device (lib/low-end.ts) or a lost context reads. Where the room may run, the document is out of sight from the
 * first paint (silo.css) and stays in the accessibility tree and the tab order; a control that takes keyboard focus
 * comes into view, and the room turns to the sheet that control stands for.
 *
 * A question typed here goes to the search page: the blank sheet travels and becomes that page. What hangs in the
 * room is in silo-content.ts. Cost here: no frame loop; one keydown listener.
 */
import { useEffect, useRef, useState, type FocusEvent, type FormEvent, type ReactNode } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { paperLink } from '../paper-link';
import { RequiredCredits } from '../SourceCredits';
import { useRoom } from './RoomHost';
import { useSiloContent } from './silo-content';
import { SILO_SECTIONS, type SiloPageId, type SiloTarget } from './silo-data';
import type { SiloFacing, SiloRecord, SiloSearch } from './silo-types';

const PAGE_TO = {
  search: '/rmh-research/search',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  reports: '/rmh-research/r-index',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
  topics: '/rmh-research/topics',
  sources: '/rmh-research/sources',
  credits: '/rmh-research/credits',
  psychology: '/rmh-research/psychology',
  'feature-leak': '/rmh-research/reports/feature-leak',
  optimization: '/rmh-research/reports/optimization',
} as const satisfies Record<SiloPageId, string>;

/** The longest question the search page takes (`parseResearchSearch`). */
const QUERY_MAX = 300;

/** A sheet that leaves the page, as a real link. */
type OnFocus = (e: FocusEvent<HTMLElement>) => void;
type OnClick = () => void;

function SheetLink({ target, className, onFocus, onClick, children }: { target: SiloTarget; className: string; onFocus?: OnFocus; onClick?: OnClick; children: ReactNode }) {
  const rest = { className, onFocus, onClick };
  switch (target.kind) {
    case 'field':
      return (
        <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: target.slug }} {...rest}>
          {children}
        </Link>
      );
    case 'researcher':
      return (
        <Link to="/rmh-research/authors/$authorId" params={{ authorId: target.id }} {...rest}>
          {children}
        </Link>
      );
    case 'rindex':
      return (
        <Link to="/rmh-research/r-index" search={{ id: target.id }} {...rest}>
          {children}
        </Link>
      );
    case 'reader':
      return (
        <Link to="/rmh-research/read/$paperId" params={{ paperId: target.workId }} {...rest}>
          {children}
        </Link>
      );
    case 'search':
      return (
        <Link to="/rmh-research/search" search={{ q: target.q }} {...rest}>
          {children}
        </Link>
      );
    case 'page':
      return (
        <Link to={PAGE_TO[target.page]} {...rest}>
          {children}
        </Link>
      );
    case 'paper':
      return <PaperLink workId={target.workId} {...rest}>{children}</PaperLink>;
    case 'external':
      return (
        <a href={target.href} rel="noopener noreferrer" {...rest}>
          {children}
        </a>
      );
  }
}

/** A link to a paper's own page, through `paperLink`, so a DOI never lands in the `$paperId` segment. */
function PaperLink({ workId, landingUrl, className, onFocus, onClick, children }: { workId: string; landingUrl?: string | null; className: string; onFocus?: OnFocus; onClick?: OnClick; children: ReactNode }) {
  const link = paperLink(workId, landingUrl);
  if (!link) return null;
  if (link.kind === 'external') {
    return (
      <a href={link.href} rel="noopener noreferrer" className={className} onFocus={onFocus}>
        {children}
      </a>
    );
  }
  return link.to === '/rmh-research/paper/doi/$' ? (
    <Link to={link.to} params={link.params} className={className} onFocus={onFocus} onClick={onClick}>
      {children}
    </Link>
  ) : (
    <Link to={link.to} params={link.params} className={className} onFocus={onFocus} onClick={onClick}>
      {children}
    </Link>
  );
}

/** `plain` leaves the note out: the Sources sheet's note is written in full under the row. */
function Face({ record, plain }: { record: SiloRecord; plain?: boolean }) {
  return (
    <>
      <span className="silo-kind">{record.kind}</span>
      <bdi dir="auto" className="silo-title">
        {record.title}
      </bdi>
      {record.meta ? (
        <bdi dir="auto" className="silo-meta">
          {record.meta}
        </bdi>
      ) : null}
      {record.note && !plain ? <span className="silo-note">{record.note}</span> : null}
    </>
  );
}

export default function SiloHome() {
  const { t } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const room = useRoom();
  const content = useSiloContent();
  const { sections, entries, below, sectionName, sectionLine, siteName, decals } = content;

  const inputRef = useRef<HTMLInputElement | null>(null);
  const headRef = useRef<HTMLHeadingElement | null>(null);

  // scene: the room has drawn, and the document is out of sight until focused. flat: the document is the page.
  const mode = room.mode === 'scene' ? 'scene' : 'flat';
  // The section whose records the document lists: the last one visited.
  const [shown, setShown] = useState(0);
  const [text, setText] = useState('');
  const [active, setActive] = useState(false);

  // The room came to a level (a wheel, a flick, a history entry): the document lists that section.
  const level = room.level;
  useEffect(() => {
    if (level > 0) setShown(level - 1);
  }, [level]);

  const search: SiloSearch = { active, text, label: sectionName.search };

  // ── what the reader does ──
  const toLevel = (next: number) => {
    const n = Math.max(0, Math.min(SILO_SECTIONS.length, next));
    content.wake();
    if (n > 0) setShown(n - 1);
    room.api?.setLevel(n);
  };
  /** `byKey`: Escape in the field. In the document the field keeps focus; in the room it goes to the records. */
  const cancelSearch = (byKey = false) => {
    setActive(false);
    if (!byKey) inputRef.current?.blur();
    else if (mode === 'scene') headRef.current?.focus({ preventScroll: true });
  };
  const openSearch = (first?: string) => {
    const input = inputRef.current;
    if (!input) return;
    if (first !== undefined) setText(first);
    setActive(true);
    input.focus({ preventScroll: true });
  };
  /** The question goes to the search page, and the blank sheet goes with it. */
  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    const q = text.trim().slice(0, QUERY_MAX);
    if (!q) return cancelSearch();
    room.api?.intend({ kind: 'section', index: 0 });
    void navigate({ to: '/rmh-research/search', search: { q } });
  };
  // The key handler is set up once and calls whatever these are now.
  const live = { toLevel, openSearch, cancelSearch, mode, active, level, room };
  const liveRef = useRef(live);
  liveRef.current = live;

  // ── the room asks the document: the blank sheet was clicked, or the wall was ──
  useEffect(() => {
    const home = room.home;
    home.current = { openSearch: () => liveRef.current.openSearch(), cancelSearch: () => liveRef.current.cancelSearch() };
    return () => {
      home.current = null;
    };
  }, [room.home]);

  // ── the blank sheet shows what the field holds ──
  const api = room.api;
  const searchKey = JSON.stringify(search);
  useEffect(() => {
    api?.setSearch(JSON.parse(searchKey) as SiloSearch);
  }, [api, searchKey]);
  const idleKey = JSON.stringify({ active: false, text: '', label: sectionName.search });
  useEffect(
    () => () => {
      // leaving home: the blank sheet is at rest
      api?.setSearch(JSON.parse(idleKey) as SiloSearch);
    },
    [api, idleKey],
  );

  // ── the keyboard ──
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      const now = liveRef.current;
      const target = e.target instanceof Element ? e.target : null;
      const field = target?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])') ?? null;
      if (field && field === inputRef.current) {
        if (e.key === 'Escape') {
          now.cancelSearch(true);
          e.preventDefault();
        }
        return;
      }
      // Keys typed into another field, or anywhere in a dialog, are not the room's.
      if (field || target?.closest('[role="dialog"], [role="alertdialog"], dialog')) return;
      // Nor are keys pressed while a sheet is on its way to the reader.
      const api = now.room.api;
      if (now.mode !== 'scene' || !api || now.room.phase !== 'room') return;
      const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
      if (!plain) return;
      // In the room, typing anywhere starts the search with that character. The document has its field in sight.
      if (e.key.length === 1 && e.key !== ' ') {
        now.openSearch(e.key);
        e.preventDefault();
        return;
      }
      // The rest moves the room. In the document these keys scroll the page, as they always do.
      switch (e.key) {
        case 'ArrowLeft':
          api.turnBy(-1);
          break;
        case 'ArrowRight':
          api.turnBy(1);
          break;
        case 'ArrowUp':
          now.toLevel(now.level + 1);
          break;
        case 'ArrowDown':
          now.toLevel(now.level - 1);
          break;
        case 'Escape':
          if (!now.active) return;
          now.cancelSearch();
          break;
        default:
          return;
      }
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const current = entries[shown] ?? [];
  const shownId = SILO_SECTIONS[shown] ?? 'search';
  // Keyboard focus on a mirrored sheet turns the room to that sheet, so a sighted keyboard reader sees where they are.
  const faceOn =
    (to: SiloFacing): OnFocus =>
    (e) => {
      if (mode === 'scene' && e.currentTarget.matches(':focus-visible')) room.api?.face(to);
    };
  // Following a mirrored sheet sends that sheet on the trip.
  const intend = (to: SiloFacing) => () => room.api?.intend(to);

  return (
    <div className="silo" data-mode={mode}>
      <div className="silo-page">
        <h1 className="silo-name">{siteName}</h1>

        <nav className="silo-secs" aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
          <ul>
            {sections.map((s, i) => (
              <li key={s.id}>
                <button
                  type="button"
                  className="silo-sec"
                  aria-current={shown === i ? 'true' : undefined}
                  onFocus={faceOn({ kind: 'section', index: i })}
                  onClick={() => toLevel(i + 1)}
                >
                  <span className="silo-sec-name">{s.name}</span>
                  <span className="silo-sec-line">{s.line}</span>
                </button>
              </li>
            ))}
          </ul>
        </nav>

        <form className="silo-ask" role="search" action="/rmh-research/search" method="get" onSubmit={onSubmit}>
          <label htmlFor="silo-q">{t('rr-silo-search-label', { defaultValue: 'Search papers' })}</label>
          <div className="silo-ask-row">
            <input
              ref={inputRef}
              id="silo-q"
              type="search"
              name="q"
              value={text}
              maxLength={QUERY_MAX}
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              enterKeyHint="search"
              onChange={(e) => {
                setText(e.target.value);
                setActive(true);
              }}
              onFocus={() => setActive(true)}
              onBlur={() => setActive(false)}
            />
            <button type="submit" className="rr-btn rr-btn--ink">
              {t('rr-search-go', { defaultValue: 'Search' })}
            </button>
          </div>
        </form>

        <section className="silo-recs" aria-labelledby="silo-recs-h">
          <h2 id="silo-recs-h" className="silo-recs-h" ref={headRef} tabIndex={-1}>
            {sectionName[shownId]}
          </h2>
          <p className="silo-recs-line">{content.asked && shownId === 'search' ? content.asked : sectionLine[shownId]}</p>
          <ul>
            {current.map((entry) => {
              const to: SiloFacing = { kind: 'record', id: entry.record.id };
              return (
                <li key={entry.record.id} className="silo-sheet">
                  <SheetLink target={entry.target} className="silo-face" onFocus={faceOn(to)} onClick={intend(to)}>
                    <Face record={entry.record} />
                  </SheetLink>
                </li>
              );
            })}
          </ul>
        </section>

        <nav className="silo-below" aria-label={t('rr-silo-more', { defaultValue: 'More pages' })}>
          <ul>
            {below.map((entry) => {
              const to: SiloFacing = { kind: 'below', id: entry.record.id };
              return (
                <li key={entry.record.id} className="silo-sheet">
                  <SheetLink target={entry.target} className="silo-face" onFocus={faceOn(to)} onClick={intend(to)}>
                    <Face record={entry.record} plain />
                  </SheetLink>
                </li>
              );
            })}
          </ul>
        </nav>

        {/* The words painted on the wall, as links to where they lead. */}
        <nav className="silo-own" aria-label={t('rr-silo-own', { defaultValue: 'Settings and account' })}>
          <ul>
            {decals.map((d) => (
              <li key={d.id}>
                <a className="silo-word" href={d.href} onFocus={faceOn({ kind: 'decal', id: d.id })}>
                  {d.text}
                </a>
              </li>
            ))}
          </ul>
        </nav>

        {/* The notices the sources' terms ask for, as the sheet's foot writes them on every other page. */}
        <div className="silo-notes rr-credits">
          <p>
            {t('rr-foot-data-2', {
              defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
            })}
          </p>
          <RequiredCredits ncbi arxiv />
        </div>
      </div>
    </div>
  );
}
