/**
 * /rmh-research, the home route: the lobby, as a document. The room itself is drawn by the scene the layout keeps
 * (RoomHost.tsx, Room.tsx); this file publishes the lobby's place (`usePublishPlace`: five places and the pulse's
 * papers, built in silo-content.ts) and draws the same list as one sheet of paper: the name, the search field, the five
 * places, the papers, the sheets held lately, the painted words and the sources' notices.
 *
 * The server sends this document, and it is what a reader with no script, no WebGL, WebGL drawn in software, a weak
 * device (lib/low-end.ts) or a lost context reads. Where the room may run, the document is out of sight from the first
 * paint (silo.css) and stays in the accessibility tree and the tab order; a control that takes keyboard focus comes
 * into view, and the room turns to the sheet that control stands for. The room's one search field is TypeAnywhere.tsx;
 * this document draws its own only when the room does not run.
 *
 * An address with a fragment that names a list (`/rmh-research#fields`) is the old address of that list: it is replaced
 * by the list's own address.
 *
 * Cost here: no frame loop and no listener.
 */
import { useEffect, useRef, type ReactNode } from 'react';
import { Link, useRouter, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useThemeStore } from '@/stores/themeStore';
import { AskField } from '../paper/AskField';
import { Rows } from '../paper/lists';
import { RequiredCredits } from '../SourceCredits';
import { SECTIONS } from '../page-keys';
import { SheetLink, Face, type OnFocus } from './SheetLink';
import { usePublishPlace, useRoom } from './RoomHost';
import { useSiloContent } from './silo-content';
import { PAGE_TO, type SiloEntry } from './silo-data';
import type { PlaceSheet, SiloFacing } from './silo-types';

/** The address of the link the reader followed from this page, kept for the way back (the page is gone meanwhile). */
let leftBy: string | null = null;

export default function SiloHome() {
  const { t } = useTranslation('c-rmh-research');
  const router = useRouter();
  const room = useRoom();
  const content = useSiloContent();
  const { lobby, below, siteName, decals } = content;
  const hash = useRouterState({ select: (s) => s.location.hash });
  usePublishPlace(lobby);

  const nameRef = useRef<HTMLHeadingElement | null>(null);

  // scene: the room has drawn, and the document is out of sight until focused. flat: the document is the page.
  const mode = room.mode === 'scene' ? 'scene' : 'flat';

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

  // ── an old address of a list: `/rmh-research#fields` is `/rmh-research/fields` ──
  useEffect(() => {
    const id = SECTIONS.find((s) => s === hash);
    if (id && id !== 'search') void router.navigate({ href: PAGE_TO[id], replace: true });
  }, [router, hash]);

  // Keyboard focus on a mirrored sheet turns the room to that sheet, so a sighted keyboard reader sees where they are.
  const faceOn =
    (to: SiloFacing): OnFocus =>
    (e) => {
      if (mode === 'scene' && e.currentTarget.matches(':focus-visible')) room.api?.face(to);
    };
  // Following a mirrored sheet sends that sheet on the trip.
  const blur = () => room.api?.blur?.();
  const intend = (to: SiloFacing) => () => room.api?.intend(to);

  const row = (sheet: PlaceSheet | SiloEntry, to: SiloFacing): ReactNode => (
    <li key={sheet.record.id} className="pp-home-sheet" data-role={'role' in sheet ? sheet.role : undefined}>
      <SheetLink target={sheet.target} className="pp-home-face" onFocus={faceOn(to)} onBlur={blur} onClick={intend(to)}>
        <Face record={sheet.record} />
      </SheetLink>
    </li>
  );
  const toggle = (id: 'light' | 'motion') => {
    const theme = useThemeStore.getState();
    if (id === 'light') theme.setStyle(theme.style === 'graphite' ? 'default' : 'graphite');
    else theme.setJellyMotion(theme.jellyMotion === 'still' ? 'lively' : 'still');
  };
  const places = lobby.sheets.filter((s) => s.role === 'place');
  const papers = lobby.sheets.filter((s) => s.role !== 'place');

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

        {mode === 'scene' ? null : (
          <div role="none" className="pp-home-ask">
            <AskField variant="page" label={t('pp-silo-ask', { defaultValue: 'Search papers and researchers' })} />
          </div>
        )}

        <nav className="pp-part pp-home-sec" aria-label={siteName}>
          <div className="pp-part-body">
            <Rows className="pp-home-list">{places.map((s) => row(s, { kind: 'sheet', id: s.record.id }))}</Rows>
          </div>
        </nav>

        {papers.length ? (
          <section className="pp-part pp-home-sec" aria-labelledby="search-h">
            <div className="pp-home-sechead">
              <h2 id="search-h" className="pp-home-secname">
                {t('pp-pl-lobby-cited', { defaultValue: 'Most cited lately' })}
              </h2>
            </div>
            <div className="pp-part-body">
              <Rows className="pp-home-list">{papers.map((s) => row(s, { kind: 'sheet', id: s.record.id }))}</Rows>
            </div>
          </section>
        ) : null}

        {below.length ? (
          <nav className="pp-part pp-home-sec pp-home-lately" aria-labelledby="pp-home-lately-h">
            <div className="pp-home-sechead">
              <h2 id="pp-home-lately-h" className="pp-home-secname">
                {t('pp-silo-lately', { defaultValue: 'Lately' })}
              </h2>
            </div>
            <div className="pp-part-body">
              <Rows className="pp-home-list">{below.map((entry, i) => row(entry, { kind: 'back', index: i }))}</Rows>
            </div>
          </nav>
        ) : null}

        {/* The words painted on the wall, as links to where they lead. */}
        <nav className="pp-home-own" aria-label={t('rr-silo-own', { defaultValue: 'Settings and account' })}>
          <ul>
            {decals.map((d) => (
              <li key={d.id}>
                {d.id === 'light' || d.id === 'motion' ? (
                  // Light and Motion are switches, here and on the wall: they never leave the page (the site's own setters)
                  // ui-handrolled-ok: the microsite's own paper kit draws this control, it takes no site-tier primitive
                  <button type="button" className="pp-act pp-home-word" onClick={() => toggle(d.id === 'light' ? 'light' : 'motion')} onFocus={faceOn({ kind: 'decal', id: d.id })} onBlur={blur}>
                    {d.text}
                  </button>
                ) : (
                  <a className="pp-act pp-home-word" href={d.href} onFocus={faceOn({ kind: 'decal', id: d.id })} onBlur={blur}>
                    {d.text}
                  </a>
                )}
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
