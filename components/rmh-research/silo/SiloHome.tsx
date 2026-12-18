/**
 * /rmh-research, the home route: the room as a document. The room itself is drawn by the scene the layout keeps
 * (RoomHost.tsx, Room.tsx); this file is the same room as one sheet of paper: the name, the search field, all six
 * sections at once (each a `section` with its name, its line and its sheets as links), the sheets held lately, the
 * painted words and the sources' notices.
 *
 * The server sends this document, and it is what a reader with no script, no WebGL, WebGL drawn in software, a weak
 * device (lib/low-end.ts) or a lost context reads: one sheet of the paper on the room's ground, in the kit's own
 * tokens. Where the room may run, the document is out of sight from the first paint (silo.css) and stays in the
 * accessibility tree and the tab order; a control that takes keyboard focus comes into view, and the room turns to the
 * sheet that control stands for.
 *
 * A question typed here goes to the search page: the blank sheet travels and becomes that page. What hangs in the
 * room is in silo-content.ts. An address with a fragment that names a section (`/rmh-research#fields`) brings that
 * level to the eye; in the document it is the browser's own anchor to that section.
 *
 * Cost here: no frame loop; one keydown listener.
 */
import { useEffect, useRef, useState, type FocusEvent, type ReactNode } from 'react';
import { Link, useRouter, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AskField } from '../paper/AskField';
import { Rows } from '../paper/lists';
import { paperLink } from '../paper-link';
import { RequiredCredits } from '../SourceCredits';
import { useRoom } from './RoomHost';
import { typeInto } from './type-into';
import { useSiloContent } from './silo-content';
import { PAGE_TO, SILO_SECTIONS, type SiloTarget } from './silo-data';
import type { SiloFacing, SiloRecord, SiloSearch } from './silo-types';

type OnFocus = (e: FocusEvent<HTMLElement>) => void;
type OnClick = () => void;

interface SheetLinkProps {
  target: SiloTarget;
  className: string;
  onFocus?: OnFocus;
  onClick?: OnClick;
  children: ReactNode;
}

/** A sheet that leaves the page, as a real link. */
function SheetLink({ target, className, onFocus, onClick, children }: SheetLinkProps) {
  const router = useRouter();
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
    case 'href':
      return (
        <a
          href={target.href}
          className={className}
          onFocus={onFocus}
          onClick={(e) => {
            // a plain click is the room's trip; a modified one is the browser's own
            if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            e.preventDefault();
            onClick?.();
            void router.navigate({ href: target.href });
          }}
        >
          {children}
        </a>
      );
    case 'external':
      return (
        <a href={target.href} rel="noopener noreferrer" {...rest}>
          {children}
        </a>
      );
  }
}

/** A link to a paper's own page, through `paperLink`, so a DOI never lands in the `$paperId` segment. */
function PaperLink({ workId, className, onFocus, onClick, children }: { workId: string; className: string; onFocus?: OnFocus; onClick?: OnClick; children: ReactNode }) {
  const link = paperLink(workId);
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

/** A sheet's wall face as a row: its title, then the kind and the meta line in the typed hand. */
function Face({ record }: { record: SiloRecord }) {
  return (
    <>
      <bdi dir="auto" className="pp-home-title">
        {record.title}
      </bdi>
      <span className="pp-home-typed">
        <span className="pp-home-kind">{record.kind}</span>
        {record.meta ? (
          <bdi dir="auto" className="pp-home-meta">
            {record.meta}
          </bdi>
        ) : null}
        {record.note ? (
          <bdi dir="auto" className="pp-home-note">
            {record.note}
          </bdi>
        ) : null}
      </span>
    </>
  );
}

/** The address of the link the reader followed from this page, kept for the way back (the page is gone meanwhile). */
let leftBy: string | null = null;

export default function SiloHome() {
  const { t } = useTranslation('c-rmh-research');
  const room = useRoom();
  const content = useSiloContent();
  const { sections, entries, below, sectionName, sectionLine, siteName, decals } = content;
  const hash = useRouterState({ select: (s) => s.location.hash });

  const askRef = useRef<HTMLDivElement | null>(null);
  const nameRef = useRef<HTMLHeadingElement | null>(null);

  // scene: the room has drawn, and the document is out of sight until focused. flat: the document is the page.
  const mode = room.mode === 'scene' ? 'scene' : 'flat';
  // The section at the eye, for `aria-current`: the last one visited.
  const [shown, setShown] = useState(0);
  const [text, setText] = useState('');
  const [active, setActive] = useState(false);

  // The room came to a level (a wheel, a flick, a history entry): the document marks that section.
  const level = room.level;
  useEffect(() => {
    if (level > 0) setShown(level - 1);
  }, [level]);

  const search: SiloSearch = { active, text, label: sectionName.search };
  const input = (): HTMLInputElement | null => askRef.current?.querySelector<HTMLInputElement>('[data-ask-input]') ?? null;

  // Back from a sheet (Escape, the head's Home, the browser's back), focus returns to the link the reader left by, or to
  // the name when they left by the wall, so the next Tab starts where they were.
  useEffect(() => {
    const was = leftBy;
    leftBy = null;
    const at = typeof document === 'undefined' ? null : document.activeElement;
    // Nothing of the reader's is moved: only the body, or the page's own main (where focus waits after a trip), gives way.
    if (!at || (at !== document.body && at.id !== 'main')) return;
    const link = was ? Array.from(document.querySelectorAll<HTMLAnchorElement>('.silo-page a[href]')).find((a) => a.getAttribute('href') === was) : null;
    (link ?? (was !== null || room.api ? nameRef.current : null))?.focus({ preventScroll: true });
    // Once, on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ── what the reader does ──
  const toLevel = (next: number) => {
    const n = Math.max(0, Math.min(SILO_SECTIONS.length, next));
    content.wake();
    if (n > 0) setShown(n - 1);
    room.api?.setLevel(n);
  };
  /** `byKey`: Escape in the field. In the document the field keeps focus; in the room it goes to the name. */
  const cancelSearch = (byKey = false) => {
    setActive(false);
    if (!byKey) input()?.blur();
    else if (mode === 'scene') nameRef.current?.focus({ preventScroll: true });
  };
  const openSearch = (first?: string) => {
    const field = input();
    if (!field) return;
    setActive(true);
    field.focus({ preventScroll: true });
    // The first key is written into the field itself, after the focus: the field's focus report carries the old
    // words, and its state catches up later than the reader's next key.
    if (first !== undefined) {
      setText(first);
      typeInto(field, first);
    }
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

  // ── a fragment that names a section brings that level to the eye ──
  // A page that led back here was already given its level by the room (Room.tsx, `before`); only a fragment that
  // arrives with the document, or changes while it is up, is applied here.
  const handled = useRef<string | null>(room.api ? hash : null);
  useEffect(() => {
    if (!api || handled.current === hash) return;
    handled.current = hash;
    const at = SILO_SECTIONS.findIndex((id) => id === hash);
    if (at >= 0) {
      setShown(at);
      api.setLevel(at + 1);
    }
  }, [api, hash]);

  // ── the keyboard ──
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      const now = liveRef.current;
      const target = e.target instanceof Element ? e.target : null;
      const field = target?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])') ?? null;
      if (field && field === input()) {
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
      // In the room, typing anywhere starts the search with that character. "/" is the field's own key (AskField).
      if (e.key.length === 1 && e.key !== ' ' && e.key !== '/') {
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

  // Keyboard focus on a mirrored sheet turns the room to that sheet, so a sighted keyboard reader sees where they are.
  const faceOn =
    (to: SiloFacing): OnFocus =>
    (e) => {
      if (mode === 'scene' && e.currentTarget.matches(':focus-visible')) room.api?.face(to);
    };
  // Following a mirrored sheet sends that sheet on the trip.
  const intend = (to: SiloFacing) => () => room.api?.intend(to);

  const sheetRow = (entry: (typeof entries)[number][number], to: SiloFacing) => (
    <li key={entry.record.id} className="pp-home-sheet">
      <SheetLink target={entry.target} className="pp-home-face" onFocus={faceOn(to)} onClick={intend(to)}>
        <Face record={entry.record} />
      </SheetLink>
    </li>
  );

  return (
    <div
      className="silo"
      data-mode={mode}
      onClickCapture={(e) => {
        const a = e.target instanceof Element ? e.target.closest('a[href]') : null;
        if (a) leftBy = a.getAttribute('href');
      }}
    >
      <div className="silo-page pp-body">
        <header className="pp-record pp-home-record">
          <h1 className="pp-title pp-home-name" ref={nameRef} tabIndex={-1}>
            {siteName}
          </h1>
        </header>

        <div
          ref={askRef}
          role="none"
          className="pp-home-ask"
          // The blank sheet is the one that travels: it is told before the field sends its question.
          onSubmitCapture={() => room.api?.intend({ kind: 'section', index: 0 })}
        >
          <AskField
            variant="page"
            initial={text}
            label={t('pp-silo-ask', { defaultValue: 'Search papers and researchers' })}
            onText={(value, focused) => {
              setText(value);
              setActive(focused);
            }}
          />
        </div>

        {sections.map((s, i) => {
          const id = SILO_SECTIONS[i] ?? 'search';
          return (
            <section key={s.id} id={id} className="pp-part pp-home-sec" aria-labelledby={`${id}-h`} aria-current={mode === 'scene' && shown === i ? 'true' : undefined}>
              <div className="pp-home-sechead">
                <h2 id={`${id}-h`} className="pp-home-secname">
                  {sectionName[id]}
                </h2>
                <p className="pp-home-line">{content.asked && id === 'search' ? content.asked : sectionLine[id]}</p>
              </div>
              <div className="pp-part-body">
                <Rows className="pp-home-list">{(entries[i] ?? []).map((entry) => sheetRow(entry, { kind: 'record', id: entry.record.id }))}</Rows>
              </div>
            </section>
          );
        })}

        {below.length ? (
          <nav className="pp-part pp-home-sec pp-home-lately" aria-labelledby="pp-home-lately-h">
            <div className="pp-home-sechead">
              <h2 id="pp-home-lately-h" className="pp-home-secname">
                {t('pp-silo-lately', { defaultValue: 'Lately' })}
              </h2>
            </div>
            <div className="pp-part-body">
              <Rows className="pp-home-list">{below.map((entry) => sheetRow(entry, { kind: 'below', id: entry.record.id }))}</Rows>
            </div>
          </nav>
        ) : null}

        {/* The words painted on the wall, as links to where they lead. */}
        <nav className="pp-home-own" aria-label={t('rr-silo-own', { defaultValue: 'Settings and account' })}>
          <ul>
            {decals.map((d) => (
              <li key={d.id}>
                <a className="pp-act pp-home-word" href={d.href} onFocus={faceOn({ kind: 'decal', id: d.id })}>
                  {d.text}
                </a>
              </li>
            ))}
          </ul>
        </nav>

        {/* The notices the sources' terms ask for, as the sheet's foot writes them on every other page. */}
        <div className="pp-home-notes">
          <p>
            {t('rr-foot-data-2', {
              defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
            })}
          </p>
          <RequiredCredits ncbi arxiv />
          <p>
            <Link to="/rmh-research/sources" hash="credits">
              {t('pp-foot-sources-credits', { defaultValue: 'Sources and credits' })}
            </Link>
          </p>
        </div>
      </div>
    </div>
  );
}
