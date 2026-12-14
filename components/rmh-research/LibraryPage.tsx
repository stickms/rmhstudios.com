/**
 * /rmh-research/library: the concept "kept by me" (FINAL.md section 8.9, kind F(ξ)). Its number first, then, under the
 * 4px rule, the kept papers as extension rows hanging from one trunk: each with its status as a word and a stroke
 * (to read dashed, reading half, done whole), the page reached in pencil ink, Read or Resume, Copy APA, its tags (each
 * a filter) and its note in the reader's pencil, and the shelf editor on demand.
 *
 * Signed in, the rows are the account's library, filtered and ordered on the server and exported by its export link.
 * Signed out, they are the papers kept in this browser (`lib/rmh-research/browser-keeps.ts`), filtered and ordered
 * here and exported in the browser with the same formatters (`cite.ts`); one line offers the sign-in, and on sign-in
 * the layout merges them into the library. The URL holds the words, tag, status and order in both, so Back undoes any
 * of them.
 */
import { useEffect, useId, useMemo, useState, type ReactNode } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useInfiniteQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import type { BrowserKeep } from '@/lib/rmh-research/browser-keeps';
import type { CiteRecord } from '@/lib/rmh-research/cite-record';
import { CITE_FORMATS, exportCitations, formatCitation, type CiteFormat } from '@/lib/rmh-research/cite';
import { libraryExportUrl } from '@/lib/rmh-research/library-actions';
import { highlightExportUrl } from '@/lib/rmh-research/highlights.contract';
import type { LibraryNotice } from '@/lib/rmh-research/library-notices.contract';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import { libraryInfiniteQueryOptions } from '@/lib/rmh-research/library.queries';
import type { LibrarySearch } from '@/lib/rmh-research/params';
import { saveTextFile } from './CitePanel';
import { CiteIcon, ReadIcon } from './icons';
import { LibraryConnections } from './LibraryConnections';
import { NoticeMark, NoticesBasis, NoticesSummary, useLibraryNotices } from './LibraryNotices';
import { formatFigure, KindMark, Tick } from './notation';
import { BrowserShelfEditor, ShelfEditor, SignInToKeep, StatusStroke, useBrowserKeeps, useStatusNames, type ReadStatus } from './SaveControl';
import { PaperA } from './rows';
import { Plate } from './Plate';

const NS = 'c-rmh-research';
const route = getRouteApi('/rmh-research/library');
const FORMAT_NAME: Record<CiteFormat, string> = { bibtex: 'BibTeX', ris: 'RIS', 'csl-json': 'CSL-JSON' };

/** One kept paper as a row shows it, wherever it is kept. */
interface Kept {
  id: string;
  title: string;
  byline: string;
  venue: string | null;
  year: number | null;
  status: ReadStatus;
  page: number | null;
  tags: string[];
  note: string;
  citation: CiteRecord;
  /** The account's highlights on it; a paper kept in this browser holds none. */
  highlights: number;
}

function fromAccount(item: SavedWorkView): Kept {
  return {
    id: item.workId,
    title: item.title,
    byline: item.authors,
    venue: item.venue,
    year: item.year,
    status: item.status,
    page: item.lastPage,
    tags: item.tags,
    note: item.note,
    citation: item.citation,
    highlights: item.highlights,
  };
}

function bylineOf(names: readonly string[], more: boolean): string {
  const shown = names.slice(0, 3).join(', ');
  return names.length > 3 || more ? `${shown} et al.` : shown;
}

function fromBrowser(k: BrowserKeep): Kept {
  return {
    id: k.id,
    title: k.rec.title,
    byline: bylineOf(k.rec.authors, k.rec.moreAuthors),
    venue: k.rec.venue,
    year: k.rec.year,
    status: k.status,
    page: k.page,
    tags: k.tags,
    note: k.note,
    citation: k.rec,
    highlights: 0,
  };
}

/** The same filters and orders the server applies, for the papers kept in this browser. */
export function filterKeeps(keeps: readonly BrowserKeep[], s: LibrarySearch): BrowserKeep[] {
  const words = (s.q ?? '').toLowerCase().split(/\s+/).filter(Boolean);
  const tag = s.tag?.toLowerCase();
  const out = keeps.filter((k) => {
    if (s.status && k.status !== s.status) return false;
    if (tag && !k.tags.some((x) => x.toLowerCase() === tag)) return false;
    if (!words.length) return true;
    const hay = [k.rec.title, k.rec.authors.join(' '), k.rec.venue ?? '', k.note].join(' ').toLowerCase();
    return words.every((w) => hay.includes(w));
  });
  if (s.sort === 'title') out.sort((a, b) => a.rec.title.localeCompare(b.rec.title));
  else if (s.sort === 'year') out.sort((a, b) => (b.rec.year ?? -Infinity) - (a.rec.year ?? -Infinity));
  // Otherwise the order they were kept in, newest first, which is how the list is stored.
  return out;
}

function Row({ item, editor, notice }: { item: Kept; editor: ReactNode; notice?: LibraryNotice | undefined }) {
  const { t, i18n } = useTranslation(NS);
  const names = useStatusNames();
  const [open, setOpen] = useState(false);
  const [said, setSaid] = useState('');
  const editorId = useId();
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(formatCitation(item.citation, 'apa'));
      setSaid(t('rr-cite-copied', { defaultValue: 'Copied.' }));
    } catch {
      setSaid(t('rr-cite-copy-failed', { defaultValue: 'The browser would not let it be copied. Select the text instead.' }));
    }
  };
  return (
    <li className="lb-row" data-status={item.status}>
      <div className="lb-row-in">
        <div className="lb-main">
          <p className="lb-status">
            <StatusStroke status={item.status} />
            <span>{names[item.status]}</span>
            {item.page ? <span className="lb-place rr-num">{t('rr-lib-place', { defaultValue: 'at p. {{n}}', n: item.page })}</span> : null}
          </p>
          <h3 className="lb-title rr-src">
            <PaperA id={item.id}>
              <bdi dir="auto">{item.title}</bdi>
            </PaperA>
          </h3>
          {notice ? <NoticeMark item={notice} /> : null}
          <p className="lb-by">
            <bdi dir="auto">{item.byline}</bdi>
            {item.venue || item.year ? (
              <>
                {' · '}
                {[item.venue, item.year].filter(Boolean).join(' · ')}
              </>
            ) : null}
          </p>
          {item.tags.length ? (
            <ul className="lb-tags" aria-label={t('rr-lbk-its-tags', { defaultValue: 'Its tags' })}>
              {item.tags.map((tag) => (
                <li key={tag}>
                  <Link to="/rmh-research/library" search={(s: LibrarySearch) => ({ ...s, tag })} className="lb-tag rr-src">
                    {tag}
                  </Link>
                </li>
              ))}
            </ul>
          ) : null}
          {item.note ? <p className="lb-note rr-src">{item.note}</p> : null}
          {item.highlights > 0 ? (
            <p className="lb-hl">
              <Link to="/rmh-research/read/$paperId" params={{ paperId: item.id }} className="rr-link">
                {t('rr-lib-highlights', {
                  defaultValue_one: '{{n}} highlight',
                  defaultValue: '{{n}} highlights',
                  n: formatFigure(item.highlights, i18n.language),
                  count: item.highlights,
                })}
              </Link>
            </p>
          ) : null}
        </div>
      </div>
      <div className="lb-acts">
        <Link to="/rmh-research/read/$paperId" params={{ paperId: item.id }} className="rr-word">
          <ReadIcon />
          {item.page ? t('rr-lib-resume', { defaultValue: 'Resume' }) : t('rr-lib-read', { defaultValue: 'Read' })}
        </Link>
        <button type="button" className="rr-word" onClick={() => void copy()}>
          <CiteIcon />
          {t('rr-lib-cite', { defaultValue: 'Copy APA' })}
        </button>
        <button type="button" className="rr-word" aria-expanded={open} aria-controls={editorId} onClick={() => setOpen((o) => !o)}>
          {open ? t('rr-lib-done-editing', { defaultValue: 'Done' }) : t('rr-lib-edit', { defaultValue: 'Tags and note' })}
        </button>
        <span className="rr-vh" aria-live="polite">
          {said}
        </span>
      </div>
      <div id={editorId} className="lb-editor" hidden={!open}>
        {open ? editor : null}
      </div>
    </li>
  );
}

/** Words, status words, the active tag as a condition with Drop, and the order words. */
/**
 * The router marks a link current when its search is a part of the page's, so a link that clears a filter
 * (`status: undefined`) would read as current under every filter. An undefined key has to match too.
 */
const FILTER_ACTIVE = { explicitUndefined: true } as const;

function Tools({
  s,
  sorts,
  here = false,
  tags,
}: {
  s: LibrarySearch;
  sorts: readonly (LibrarySearch['sort'] | undefined)[];
  /** The papers kept in this browser, whose own order is the order they were kept in. */
  here?: boolean;
  tags?: ReactNode;
}) {
  const { t } = useTranslation(NS);
  const names = useStatusNames();
  const navigate = useNavigate({ from: '/rmh-research/library' });
  const [draft, setDraft] = useState(s.q ?? '');
  useEffect(() => setDraft(s.q ?? ''), [s.q]);
  const setSearch = (patch: Partial<LibrarySearch>) => void navigate({ search: (prev: LibrarySearch) => ({ ...prev, ...patch }), replace: true });
  const sortName = (o: LibrarySearch['sort'] | undefined) =>
    o === 'added' || (o === undefined && here)
      ? t('rr-lbk-sort-added', { defaultValue: 'kept' })
      : o === 'year'
        ? t('rr-lbk-sort-year', { defaultValue: 'year' })
        : o === 'title'
          ? t('rr-lbk-sort-title', { defaultValue: 'title' })
          : t('rr-lbk-sort-updated', { defaultValue: 'changed' });
  return (
    <div className="lb-tools">
      <form
        className="lb-find"
        role="search"
        onSubmit={(e) => {
          e.preventDefault();
          setSearch({ q: draft.trim() || undefined });
        }}
      >
        <label htmlFor="lb-q" className="lb-find-label">
          {here
            ? t('rr-lbk-find-here', { defaultValue: 'Find in these' })
            : t('rr-lib-find', { defaultValue: 'Find in your library' })}
        </label>
        <div className="lb-find-row">
          <input
            id="lb-q"
            className="rr-input lb-find-input"
            type="search"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => {
              if ((draft.trim() || undefined) !== s.q) setSearch({ q: draft.trim() || undefined });
            }}
            placeholder={t('rr-lib-find-hint', { defaultValue: 'Title, author, journal or note' })}
            maxLength={200}
          />
          <button type="submit" className="rr-btn">
            {t('rr-lbk-find-go', { defaultValue: 'Find' })}
          </button>
        </div>
      </form>
      <nav className="lb-words" aria-label={t('rr-lib-status-filter', { defaultValue: 'How far along' })}>
        {([undefined, 'to_read', 'reading', 'done'] as const).map((st) => (
          <Link
            key={st ?? 'all'}
            to="/rmh-research/library"
            search={(prev: LibrarySearch) => ({ ...prev, status: st })}
            activeOptions={FILTER_ACTIVE}
            className="rr-tab"
            aria-current={s.status === st ? 'page' : undefined}
            replace
          >
            {st ? <StatusStroke status={st} /> : null}
            {st ? names[st] : t('rr-lib-all', { defaultValue: 'All' })}
          </Link>
        ))}
      </nav>
      <nav className="lb-words" aria-label={t('rr-lbk-ordered-by', { defaultValue: 'ordered by' })}>
        <span className="rr-label" aria-hidden="true">
          {t('rr-lbk-ordered-by', { defaultValue: 'ordered by' })}
        </span>
        {sorts.map((o) => (
          <Link
            key={o ?? 'default'}
            to="/rmh-research/library"
            search={(prev: LibrarySearch) => ({ ...prev, sort: o })}
            activeOptions={FILTER_ACTIVE}
            className="rr-tab"
            aria-current={s.sort === o ? 'page' : undefined}
            replace
          >
            {sortName(o)}
          </Link>
        ))}
      </nav>
      {s.tag ? (
        <div className="lb-cond">
          <span className="lb-cond-branch" aria-hidden="true" />
          <span className="rr-label">{t('rr-lbk-tagged', { defaultValue: 'tagged' })}</span>
          <span className="lb-tag rr-src">{s.tag}</span>
          <Link
            to="/rmh-research/library"
            search={(prev: LibrarySearch) => ({ ...prev, tag: undefined })}
            activeOptions={FILTER_ACTIVE}
            className="rr-word"
            aria-label={t('rr-lbk-drop-tag', { defaultValue: 'Drop the tag {{tag}}', tag: s.tag })}
            replace
          >
            {t('rr-lbk-drop', { defaultValue: 'Drop' })}
          </Link>
        </div>
      ) : null}
      {tags}
    </div>
  );
}

function Empty({ filtered }: { filtered: boolean }) {
  const { t } = useTranslation(NS);
  return (
    <div className="lb-empty">
      <p className="lb-empty-line">
        <span className="lb-empty-mark" aria-hidden="true">
          <span className="lb-empty-stroke" />
          <Tick />
        </span>
        <span>
          {filtered
            ? t('rr-lib-none-match', { defaultValue: 'Nothing here matches.' })
            : t('rr-lbk-empty', { defaultValue: 'Nothing kept yet. Keep a paper from its page or a search.' })}
        </span>
      </p>
      {filtered ? (
        <Link to="/rmh-research/library" className="rr-btn">
          {t('rr-lib-clear', { defaultValue: 'Clear the filters' })}
        </Link>
      ) : (
        <Link to="/rmh-research/search" className="rr-btn rr-btn--primary">
          {t('rr-nav-search', { defaultValue: 'Search' })}
        </Link>
      )}
    </div>
  );
}

function Head({ count, here, exports }: { count: number | null; here: boolean; exports: ReactNode }) {
  const { t, i18n } = useTranslation(NS);
  const n = count === null ? null : formatFigure(count, i18n.language);
  return (
    <header className="lb-head">
      <KindMark kind="concept" detail={t('rr-lbk-kind', { defaultValue: 'kept by me' })} />
      <div className="lb-head-row">
        <h1 className="lb-number">
          {n === null ? (
            <span className="rr-skel lb-number-skel" />
          ) : here ? (
            t('rr-lbk-h-here', { defaultValue: '{{n}} kept in this browser', n })
          ) : (
            t('rr-lbk-h-in', { defaultValue: '{{n}} kept in your library', n })
          )}
        </h1>
        {exports}
      </div>
      <Plate placement="library" className="lb-plate" />
    </header>
  );
}

function SignedOut() {
  const { t } = useTranslation(NS);
  const s = route.useSearch();
  const keeps = useBrowserKeeps();
  const shown = useMemo(() => filterKeeps(keeps, s), [keeps, s]);
  const filtered = !!(s.q || s.tag || s.status);
  const save = (f: CiteFormat) => {
    const file = exportCitations(
      shown.map((k) => k.rec),
      f,
    );
    saveTextFile(file.text, `rmh-research-kept.${file.ext}`, file.mime);
  };
  return (
    <div className="rr-wrap lb">
      <Head
        count={keeps.length}
        here
        exports={
          shown.length ? (
            <div className="lb-export" role="group" aria-label={t('rr-lib-export', { defaultValue: 'Export for a reference manager' })}>
              <span className="rr-label">
                {filtered ? t('rr-lib-export-these', { defaultValue: 'Export these' }) : t('rr-lib-export-all', { defaultValue: 'Export all' })}
              </span>
              {CITE_FORMATS.map((f) => (
                <button key={f} type="button" className="rr-word" onClick={() => save(f)}>
                  {FORMAT_NAME[f]}
                </button>
              ))}
            </div>
          ) : null
        }
      />
      <div className="lb-signin">
        <p>{t('rr-lbk-here-line', { defaultValue: 'These stay in this browser. Nothing is sent anywhere.' })}</p>
        <SignInToKeep />
      </div>
      <Tools s={s} here sorts={[undefined, 'year', 'title']} />
      {shown.length === 0 ? (
        <Empty filtered={filtered} />
      ) : (
        <ol className="lb-list">
          {shown.map((k) => (
            <Row key={k.id} item={fromBrowser(k)} editor={<BrowserShelfEditor keep={k} inLibrary />} />
          ))}
        </ol>
      )}
    </div>
  );
}

/** The library's two views: the papers as a list, and how they connect (PR3, F7). The tag carries across. */
function Views({ s }: { s: LibrarySearch }) {
  const { t } = useTranslation(NS);
  const views = [
    [undefined, t('rr-lib-view-papers', { defaultValue: 'Your papers' })],
    ['connections', t('rr-lib-view-connections', { defaultValue: 'How they connect' })],
    ['map', t('rr-lib-view-map', { defaultValue: 'As a map' })],
  ] as const;
  return (
    <nav className="lb-words lb-views" aria-label={t('rr-lib-views', { defaultValue: 'Views of your library' })}>
      {views.map(([v, name]) => (
        <Link
          key={v ?? 'papers'}
          to="/rmh-research/library"
          search={(prev: LibrarySearch) => ({ ...prev, view: v })}
          activeOptions={FILTER_ACTIVE}
          className="rr-tab"
          aria-current={s.view === v ? 'page' : undefined}
          replace
        >
          {name}
        </Link>
      ))}
    </nav>
  );
}

function Shelf() {
  const { t, i18n } = useTranslation(NS);
  const s = route.useSearch();
  const list = useInfiniteQuery(libraryInfiniteQueryOptions(s));
  const first = list.data?.pages[0];
  const items = list.data?.pages.flatMap((p) => p.items) ?? [];
  const filtered = !!(s.q || s.tag || s.status);
  const notices = useLibraryNotices(!list.isPending && !list.isError && (first?.total ?? 0) > 0);
  const noticeOf = useMemo(() => new Map((notices.data?.items ?? []).map((n) => [n.workId, n])), [notices.data]);
  const tagCloud = (
    first?.tags.length ? (
            <ul className="lb-tagcloud" aria-label={t('rr-lib-tags', { defaultValue: 'Your tags' })}>
              {first.tags.map(({ tag, count }) => (
                <li key={tag}>
                  <Link
                    to="/rmh-research/library"
                    search={(prev: LibrarySearch) => ({ ...prev, tag: prev.tag === tag ? undefined : tag })}
                    activeOptions={FILTER_ACTIVE}
                    className="lb-tag rr-src"
                    aria-current={s.tag === tag ? 'true' : undefined}
                    replace
                  >
                    {tag} <span className="rr-num lb-tag-n">{formatFigure(count, i18n.language)}</span>
                  </Link>
                </li>
              ))}
            </ul>
          ) : null
  );

  return (
    <div className="rr-wrap lb">
      <Head
        count={first ? first.total : null}
        here={false}
        exports={
          <div className="lb-export" role="group" aria-label={t('rr-lib-export', { defaultValue: 'Export for a reference manager' })}>
            <span className="rr-label">
              {filtered ? t('rr-lib-export-these', { defaultValue: 'Export these' }) : t('rr-lib-export-all', { defaultValue: 'Export all' })}
            </span>
            {CITE_FORMATS.map((f) => (
              <a key={f} className="rr-word" href={libraryExportUrl(f, { tag: s.tag, status: s.status })} download>
                {FORMAT_NAME[f]}
              </a>
            ))}
            <span className="rr-label lb-export-quotes">{t('rr-lib-export-quotes', { defaultValue: 'Your highlights as quotes' })}</span>
            <a className="rr-word" href={highlightExportUrl('md')} download>
              {t('rr-lib-quotes-md', { defaultValue: 'Markdown' })}
            </a>
            <a className="rr-word" href={highlightExportUrl('csv')} download>
              {t('rr-lib-quotes-csv', { defaultValue: 'CSV' })}
            </a>
          </div>
        }
      />
      <Views s={s} />
      {s.view ? (
        <>
          {tagCloud}
          <LibraryConnections tag={s.tag} view={s.view === 'map' ? 'map' : 'lists'} />
        </>
      ) : (
        <>
          <Tools s={s} sorts={[undefined, 'added', 'year', 'title']} tags={tagCloud} />
          {list.isPending ? (
            <ol className="lb-list" aria-busy="true">
              {[0, 1, 2, 3].map((i) => (
                <li key={i} className="lb-row lb-row--ghost">
                  <span className="rr-skel" style={{ width: '30%' }} />
                  <span className="rr-skel" style={{ width: '70%', height: 22 }} />
                  <span className="rr-skel" style={{ width: '50%' }} />
                </li>
              ))}
            </ol>
          ) : list.isError ? (
            <div className="lb-empty" role="alert">
              <p className="lb-empty-line">
                <span className="lb-empty-mark" aria-hidden="true">
                  <span className="lb-empty-stroke" />
                  <Tick />
                </span>
                <span>{t('rr-lbk-error', { defaultValue: 'Your library did not load. Try again.' })}</span>
              </p>
              <button type="button" className="rr-btn" onClick={() => void list.refetch()}>
                {t('rr-retry', { defaultValue: 'Try again' })}
              </button>
            </div>
          ) : items.length === 0 ? (
            <Empty filtered={filtered} />
          ) : (
            <>
              <NoticesSummary data={notices.data} />
              <ol className="lb-list" aria-busy={list.isFetching}>
                {items.map((item) => (
                  <Row
                    key={item.workId}
                    item={fromAccount(item)}
                    notice={noticeOf.get(item.workId)}
                    // The editor refreshes the whole library after each change, this list included.
                    editor={<ShelfEditor item={item} onChange={() => undefined} inLibrary />}
                  />
                ))}
              </ol>
              {list.hasNextPage ? (
                <div className="lb-more">
                  <button type="button" className="rr-btn" onClick={() => void list.fetchNextPage()} disabled={list.isFetchingNextPage}>
                    {t('rr-lib-more', { defaultValue: 'Show more' })}
                  </button>
                </div>
              ) : null}
              <NoticesBasis data={notices.data} failed={notices.isError} />
            </>
          )}
        </>
      )}
    </div>
  );
}


export default function LibraryPage() {
  const { data: session, isPending } = useSession();
  if (!session) {
    return isPending ? (
      <div className="rr-wrap lb">
        <span className="rr-skel" style={{ width: '40%', height: 44, marginTop: 40 }} />
      </div>
    ) : (
      <SignedOut />
    );
  }
  return <Shelf />;
}
