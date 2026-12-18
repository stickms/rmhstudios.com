/**
 * /rmh-research/library: the papers the reader keeps, on the paper kit. The placard says what it is and how many are
 * kept; then parts: notices on kept papers, the papers (find, how far along, order, tags, the two views) with a row each
 * (Resume or Read, Copy citation, Edit, Remove), the weekly watches, and the export.
 *
 * Signed in, the rows are the account's library, filtered and ordered on the server and exported by its export link.
 * Signed out, they are the papers kept in this browser (`lib/rmh-research/browser-keeps.ts`), filtered and ordered
 * here and exported in the browser with the same formatters (`cite.ts`); one line offers the sign-in, and on sign-in
 * the layout merges them into the library. The URL holds the words, tag, status, order and view in both, so Back
 * undoes any of them.
 */
import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { dropKeep, updateKeep, type BrowserKeep } from '@/lib/rmh-research/browser-keeps';
import type { CiteRecord } from '@/lib/rmh-research/cite-record';
import { CITE_FORMATS, exportCitations, formatCitation, type CiteFormat } from '@/lib/rmh-research/cite';
import { libraryExportUrl, removeSaved, updateSaved } from '@/lib/rmh-research/library-actions';
import { highlightExportUrl } from '@/lib/rmh-research/highlights.contract';
import { highlightsKey } from '@/lib/rmh-research/highlights.queries';
import type { LibraryNotice } from '@/lib/rmh-research/library-notices.contract';
import { LIBRARY_LIMITS, type SavedWorkView } from '@/lib/rmh-research/library.contract';
import { LIBRARY_KEY, libraryInfiniteQueryOptions } from '@/lib/rmh-research/library.queries';
import type { LibrarySearch } from '@/lib/rmh-research/params';
import { watchListOptions } from '@/lib/rmh-research/watches.queries';
import { LibraryConnections } from './LibraryConnections';
import { NoticeMark, NoticesBasis, NoticesList, PaperName, useLibraryNotices } from './LibraryNotices';
import { Act, ActLine, Check, Choice, Confirm, Field } from './paper/controls';
import { formatFigure } from './paper/figures';
import { Empty, Failed, Loading, Rows } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { type ReadStatus, useBrowserKeeps, useSignInHref, useStatusNames } from './SaveControl';
import { WatchList } from './Watches';

const NS = 'c-rmh-research';
const route = getRouteApi('/rmh-research/library');
const LIB = '/rmh-research/library';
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

/** The tags of the papers kept in this browser, most used first, with their counts. */
function tagCounts(keeps: readonly BrowserKeep[]): { tag: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const k of keeps) for (const tag of k.tags) counts.set(tag, (counts.get(tag) ?? 0) + 1);
  return [...counts].map(([tag, count]) => ({ tag, count })).sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag));
}

/** A text file saved from the browser. */
function saveText(text: string, name: string, mime: string) {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

// ── Changing one kept paper, wherever it is kept ─────────────────────────

type ShelfPatch = Partial<{ status: ReadStatus; tags: string[]; note: string }>;

interface Ops {
  patch: (p: ShelfPatch) => void;
  remove: () => void;
  busy: boolean;
  /** What the last change said, for a screen reader and the sighted reader alike. */
  said: string;
}

function useAccountOps(item: SavedWorkView): Ops {
  const { t } = useTranslation(NS);
  const qc = useQueryClient();
  const [said, setSaid] = useState('');
  const patch = useMutation({
    mutationFn: (body: ShelfPatch) => updateSaved({ id: item.workId, ...body }),
    onSuccess: () => {
      setSaid(t('rr-save-kept', { defaultValue: 'Saved.' }));
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
    },
    onError: () => setSaid(t('rr-save-failed', { defaultValue: 'That did not save. Try again.' })),
  });
  const remove = useMutation({
    mutationFn: () => removeSaved(item.workId),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
      void qc.invalidateQueries({ queryKey: highlightsKey(item.workId) });
    },
    onError: () => setSaid(t('pp-lib-remove-failed', { defaultValue: 'It was not removed. Try again.' })),
  });
  return { patch: (p) => patch.mutate(p), remove: () => remove.mutate(), busy: patch.isPending || remove.isPending, said };
}

function useBrowserOps(keep: BrowserKeep): Ops {
  const { t } = useTranslation(NS);
  const [said, setSaid] = useState('');
  return {
    patch: (p) => setSaid(updateKeep(keep.id, p) ? t('rr-keep-kept-here', { defaultValue: 'Kept in this browser.' }) : ''),
    remove: () => dropKeep(keep.id),
    busy: false,
    said,
  };
}

/** How far along, tags and a note: what one kept paper carries, drawn as paper fields. */
function RowEditor({ item, ops }: { item: Kept; ops: Ops }) {
  const { t } = useTranslation(NS);
  const names = useStatusNames();
  const [note, setNote] = useState(item.note);
  const [tag, setTag] = useState('');
  useEffect(() => setNote(item.note), [item.note]);
  const addTag = () => {
    const next = tag.trim();
    setTag('');
    if (!next || item.tags.some((x) => x.toLowerCase() === next.toLowerCase())) return;
    ops.patch({ tags: [...item.tags, next] });
  };
  return (
    <div className="pp-lib-editor">
      <Choice<ReadStatus>
        label={t('rr-save-status', { defaultValue: 'How far along' })}
        value={item.status}
        options={(['to_read', 'reading', 'done'] as const).map((s) => ({ value: s, label: names[s], disabled: ops.busy }))}
        onChange={(status) => ops.patch({ status })}
      />
      <div className="pp-lib-tagedit">
        <span className="pp-lib-label">{t('rr-save-tags', { defaultValue: 'Tags' })}</span>
        {item.tags.length ? (
          <ul className="pp-lib-taglist">
            {item.tags.map((x) => (
              <li key={x}>
                <bdi dir="auto">{x}</bdi>
                <Act
                  onClick={() => ops.patch({ tags: item.tags.filter((y) => y !== x) })}
                  disabled={ops.busy}
                  aria-label={t('rr-save-tag-remove', { defaultValue: 'Remove the tag {{tag}}', tag: x })}
                >
                  {t('pp-lib-tag-remove', { defaultValue: 'Remove' })}
                </Act>
              </li>
            ))}
          </ul>
        ) : null}
        <Field
          label={t('pp-lib-add-tag', { defaultValue: 'Add a tag' })}
          value={tag}
          onChange={(e) => setTag(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              addTag();
            }
          }}
          onBlur={addTag}
          maxLength={LIBRARY_LIMITS.tagLength}
          disabled={ops.busy || item.tags.length >= LIBRARY_LIMITS.tags}
          autoComplete="off"
        />
      </div>
      <Field
        multiline
        label={t('rr-save-note', { defaultValue: 'Note' })}
        value={note}
        maxLength={LIBRARY_LIMITS.note}
        onChange={(e) => setNote(e.target.value)}
        onBlur={() => {
          if (note !== item.note) ops.patch({ note });
        }}
        placeholder={t('rr-save-note-hint', { defaultValue: 'What this paper is for, what to check, where it disagrees.' })}
      />
    </div>
  );
}

const REMOVED = 'library-removed';

/** The polite voice for a removal: a row's own live region goes with the row, so this one stays on the sheet. */
function RemovedNote() {
  const [said, setSaid] = useState('');
  useEffect(() => {
    const on = (e: Event) => setSaid(String((e as CustomEvent<string>).detail ?? ''));
    window.addEventListener(REMOVED, on);
    return () => window.removeEventListener(REMOVED, on);
  }, []);
  return (
    <span className="pp-vh" role="status" aria-live="polite">
      {said}
    </span>
  );
}

function ShelfRow({ item, ops, notice, here }: { item: Kept; ops: Ops; notice?: LibraryNotice | undefined; here: boolean }) {
  const { t, i18n } = useTranslation(NS);
  const names = useStatusNames();
  const [open, setOpen] = useState(false);
  const [asking, setAsking] = useState(false);
  const [copied, setCopied] = useState('');
  const editorId = useId();
  const row = useRef<HTMLLIElement>(null);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(formatCitation(item.citation, 'apa'));
      setCopied(t('pp-copied', { defaultValue: 'Copied' }));
      setTimeout(() => setCopied(''), 2000);
    } catch {
      setCopied(t('rr-cite-copy-failed', { defaultValue: 'The browser would not let it be copied. Select the text instead.' }));
    }
  };
  const typed = [
    names[item.status],
    item.page ? t('pp-lib-page', { defaultValue: 'p. {{n}}', n: item.page }) : null,
    item.highlights > 0
      ? t('rr-lib-highlights', {
          defaultValue_one: '{{n}} highlight',
          defaultValue: '{{n}} highlights',
          n: formatFigure(item.highlights, i18n.language),
          count: item.highlights,
        })
      : null,
    item.tags.length ? item.tags.join(', ') : null,
  ].filter(Boolean);
  const by = [item.byline, item.venue, item.year].filter(Boolean).join(' · ');
  return (
    <li ref={row} data-status={item.status}>
      <div className="pp-paper-row">
        <p className="pp-paper-title">
          <PaperName id={item.id}>
            <bdi dir="auto">{item.title}</bdi>
          </PaperName>
        </p>
        {by ? (
          <p className="pp-paper-authors">
            <bdi dir="auto">{by}</bdi>
          </p>
        ) : null}
        <p className="pp-row-typed">{typed.join(' · ')}</p>
        {notice ? (
          <p className="pp-lib-flag">
            <NoticeMark item={notice} />
          </p>
        ) : null}
        {item.note ? (
          <p className="pp-lib-quote" dir="auto">
            {item.note}
          </p>
        ) : null}
        <ActLine className="pp-lib-acts">
          <Act to="/rmh-research/read/$paperId" params={{ paperId: item.id }}>
            {item.page ? t('rr-lib-resume', { defaultValue: 'Resume' }) : t('rr-lib-read', { defaultValue: 'Read' })}
          </Act>
          <Act onClick={() => void copy()}>{copied || t('pp-lib-copy-cite', { defaultValue: 'Copy citation' })}</Act>
          <Act aria-expanded={open} aria-controls={editorId} onClick={() => setOpen((o) => !o)}>
            {open ? t('pp-lib-close-editing', { defaultValue: 'Close' }) : t('pp-lib-edit', { defaultValue: 'Edit' })}
          </Act>
          <Act tone="stamp" onClick={() => setAsking(true)} disabled={ops.busy}>
            {t('pp-lib-remove', { defaultValue: 'Remove' })}
          </Act>
        </ActLine>
        <span className="pp-vh" role="status" aria-live="polite">
          {copied}
        </span>
        <div id={editorId} hidden={!open}>
          {open ? <RowEditor item={item} ops={ops} /> : null}
        </div>
        {ops.said ? (
          <p className="pp-lib-note" role="status">
            {ops.said}
          </p>
        ) : null}
      </div>
      {asking ? (
        <Confirm
          title={
            here
              ? t('pp-lib-remove-q-here', { defaultValue: 'Remove this paper from this browser?' })
              : t('pp-lib-remove-q', { defaultValue: 'Remove this paper from your library?' })
          }
          body={
            <>
              <p>
                <bdi dir="auto">{item.title}</bdi>
              </p>
              {item.highlights > 0 ? (
                <p>
                  {t('pp-lib-remove-hl', {
                    defaultValue_one: 'Its highlight goes with it.',
                    defaultValue: 'Its {{count}} highlights go with it.',
                    count: item.highlights,
                  })}
                </p>
              ) : null}
            </>
          }
          confirm={t('pp-lib-remove', { defaultValue: 'Remove' })}
          onConfirm={() => {
            // Focus goes to the next row's first control, else the one before, else the list's heading.
            const near = row.current?.nextElementSibling ?? row.current?.previousElementSibling ?? null;
            const next = near?.querySelector<HTMLElement>('a[href], button:not([disabled])') ?? document.getElementById('papers-h');
            setAsking(false);
            ops.remove();
            window.dispatchEvent(
              new CustomEvent(REMOVED, {
                detail: here
                  ? t('pp-lib-removed-here', { defaultValue: 'Removed from this browser.' })
                  : t('pp-lib-removed', { defaultValue: 'Removed from your library.' }),
              }),
            );
            if (next && next.id === 'papers-h') next.tabIndex = -1;
            window.setTimeout(() => next?.focus(), 0);
          }}
          onCancel={() => setAsking(false)}
        />
      ) : null}
    </li>
  );
}

function AccountRow({ item, notice }: { item: SavedWorkView; notice?: LibraryNotice | undefined }) {
  const ops = useAccountOps(item);
  return <ShelfRow item={fromAccount(item)} ops={ops} notice={notice} here={false} />;
}

function BrowserRow({ keep }: { keep: BrowserKeep }) {
  const ops = useBrowserOps(keep);
  return <ShelfRow item={fromBrowser(keep)} ops={ops} here />;
}

// ── Find, how far along, order, tags, view ───────────────────────────────

type SortWord = 'kept' | 'year' | 'title' | 'changed';
const SORT_OF: Record<SortWord, LibrarySearch['sort']> = { kept: 'added', year: 'year', title: 'title', changed: undefined };

function Tools({ s, here, tags }: { s: LibrarySearch; here: boolean; tags: readonly { tag: string; count: number }[] }) {
  const { t, i18n } = useTranslation(NS);
  const names = useStatusNames();
  const navigate = useNavigate({ from: LIB });
  const [draft, setDraft] = useState(s.q ?? '');
  useEffect(() => setDraft(s.q ?? ''), [s.q]);
  const setSearch = (patch: Partial<LibrarySearch>) => void navigate({ search: (prev: LibrarySearch) => ({ ...prev, ...patch }), replace: true });
  // Kept papers in this browser are in the order they were kept unless asked; the account's own is the order changed.
  const sortNow: SortWord = s.sort === 'year' ? 'year' : s.sort === 'title' ? 'title' : s.sort === 'added' || (here && !s.sort) ? 'kept' : 'changed';
  const sortWords: readonly SortWord[] = here ? ['kept', 'year', 'title'] : ['kept', 'year', 'title', 'changed'];
  const sortName: Record<SortWord, string> = {
    kept: t('pp-lib-sort-kept', { defaultValue: 'Kept' }),
    year: t('pp-lib-sort-year', { defaultValue: 'Year' }),
    title: t('pp-lib-sort-title', { defaultValue: 'Title' }),
    changed: t('pp-lib-sort-changed', { defaultValue: 'Changed' }),
  };
  const statusNow = s.status ?? 'all';
  const to = (patch: Partial<LibrarySearch>) => ({ to: LIB, search: { ...s, ...patch }, replace: true });
  return (
    <div className="pp-lib-tools">
      <form
        role="search"
        onSubmit={(e) => {
          e.preventDefault();
          setSearch({ q: draft.trim() || undefined });
        }}
      >
        <Field
          type="search"
          label={here ? t('rr-lbk-find-here', { defaultValue: 'Find in these' }) : t('rr-lib-find', { defaultValue: 'Find in your library' })}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => {
            if ((draft.trim() || undefined) !== s.q) setSearch({ q: draft.trim() || undefined });
          }}
          maxLength={200}
        />
      </form>
      <Choice<string>
        label={t('rr-lib-status-filter', { defaultValue: 'How far along' })}
        value={statusNow}
        options={[
          { value: 'all', label: t('rr-lib-all', { defaultValue: 'All' }), link: to({ status: undefined }) },
          ...(['to_read', 'reading', 'done'] as const).map((st) => ({ value: st, label: names[st], link: to({ status: st }) })),
        ]}
      />
      <Choice<SortWord>
        label={t('pp-lib-order', { defaultValue: 'Order' })}
        value={sortNow}
        options={sortWords.map((w) => ({ value: w, label: sortName[w], link: to({ sort: SORT_OF[w] === 'added' && here ? undefined : SORT_OF[w] }) }))}
      />
      {tags.length ? (
        <div className="pp-lib-tags" role="group" aria-label={t('rr-lib-tags', { defaultValue: 'Your tags' })}>
          <span className="pp-lib-label">{t('rr-lib-tags', { defaultValue: 'Your tags' })}</span>
          <div className="pp-lib-tagrow">
            {tags.map(({ tag, count }) => (
              <Check
                key={tag}
                label={<bdi dir="auto">{tag}</bdi>}
                count={formatFigure(count, i18n.language)}
                checked={s.tag === tag}
                onChange={() => setSearch({ tag: s.tag === tag ? undefined : tag })}
              />
            ))}
          </div>
        </div>
      ) : s.tag ? (
        <Check label={<bdi dir="auto">{s.tag}</bdi>} checked onChange={() => setSearch({ tag: undefined })} />
      ) : null}
    </div>
  );
}

function Views({ s }: { s: LibrarySearch }) {
  const { t } = useTranslation(NS);
  const to = (view: LibrarySearch['view']) => ({ to: LIB, search: { ...s, view }, replace: true });
  return (
    <Choice<string>
      label={t('rr-lib-views', { defaultValue: 'Views of your library' })}
      value={s.view ?? 'list'}
      options={[
        { value: 'list', label: t('pp-lib-view-list', { defaultValue: 'List' }), link: to(undefined) },
        { value: 'connections', label: t('pp-lib-view-connections', { defaultValue: 'Connections' }), link: to('connections') },
        { value: 'map', label: t('pp-lib-view-map', { defaultValue: 'Map' }), link: to('map') },
      ]}
    />
  );
}

function NoneHere({ filtered }: { filtered: boolean }) {
  const { t } = useTranslation(NS);
  return filtered ? (
    <Empty act={<Act to={LIB}>{t('pp-lib-clear-filters', { defaultValue: 'Clear filters' })}</Act>}>{t('rr-lib-none-match', { defaultValue: 'Nothing here matches.' })}</Empty>
  ) : (
    <Empty act={<Act to="/rmh-research/search">{t('rr-nav-search', { defaultValue: 'Search' })}</Act>}>
      {t('pp-lib-empty', { defaultValue: 'Nothing kept yet.' })}
    </Empty>
  );
}

/** The format, and what is saved: these papers or all of them, and for a member the highlights as quotes. */
function ExportPart({ filtered, here, onSave, urls }: { filtered: boolean; here: boolean; onSave?: (f: CiteFormat, all: boolean) => void; urls?: (f: CiteFormat, all: boolean) => string }) {
  const { t } = useTranslation(NS);
  const [format, setFormat] = useState<CiteFormat>('bibtex');
  const act = (all: boolean) => {
    const label = all ? t('rr-lib-export-all', { defaultValue: 'Export all' }) : t('rr-lib-export-these', { defaultValue: 'Export these' });
    return urls ? (
      <Act key={String(all)} href={urls(format, all)}>
        {label}
      </Act>
    ) : (
      <Act key={String(all)} onClick={() => onSave?.(format, all)}>
        {label}
      </Act>
    );
  };
  return (
    <Part label={t('pp-lib-export', { defaultValue: 'Export' })} id="export">
      <Choice<CiteFormat>
        label={t('rr-lib-export', { defaultValue: 'Export for a reference manager' })}
        value={format}
        onChange={setFormat}
        options={CITE_FORMATS.map((f) => ({ value: f, label: FORMAT_NAME[f] }))}
      />
      <ActLine>
        {filtered ? act(false) : null}
        {act(true)}
      </ActLine>
      {here ? (
        <p className="pp-lib-note">{t('pp-lib-stays', { defaultValue: 'These stay in this browser.' })}</p>
      ) : (
        <>
          <span className="pp-lib-label">{t('rr-lib-export-quotes', { defaultValue: 'Your highlights as quotes' })}</span>
          <ActLine>
            <Act href={highlightExportUrl('md')}>{t('rr-lib-quotes-md', { defaultValue: 'Markdown' })}</Act>
            <Act href={highlightExportUrl('csv')}>{t('rr-lib-quotes-csv', { defaultValue: 'CSV' })}</Act>
          </ActLine>
        </>
      )}
    </Part>
  );
}

function WatchesPart() {
  const { t } = useTranslation(NS);
  const q = useQuery(watchListOptions(true));
  if (!q.data || q.data.watches.length === 0) return null;
  return (
    <Part label={t('pp-lib-watches', { defaultValue: 'Watches' })} id="watches">
      <WatchList />
    </Part>
  );
}

// ── The two states of the page ───────────────────────────────────────────

function Record({
  count,
  here,
  signIn,
  extra,
}: {
  count: number | null;
  here: boolean;
  signIn?: string | undefined;
  extra?: boolean;
}) {
  const { t, i18n } = useTranslation(NS);
  const n = count === null ? null : formatFigure(count, i18n.language);
  return (
    <SheetRecord
      kind={t('pp-lib-kind', { defaultValue: 'Library' })}
      title={t('pp-lib-title', { defaultValue: 'Your library' })}
      lines={here ? [t('pp-lib-signin-line', { defaultValue: 'Sign in to keep these on your account.' })] : undefined}
      typed={
        n === null
          ? undefined
          : here
            ? t('pp-lib-count-here', { defaultValue: '{{n}} kept in this browser', n })
            : t('pp-lib-count', { defaultValue: '{{n}} kept', n })
      }
      first={<Act primary to="/rmh-research/read">{t('pp-lib-read-pdf', { defaultValue: 'Read a PDF you have' })}</Act>}
      actions={
        <>
          {extra ? <Act href="#export">{t('pp-lib-export', { defaultValue: 'Export' })}</Act> : null}
          {here && signIn ? <Act href={signIn}>{t('pp-lib-signin', { defaultValue: 'Sign in' })}</Act> : null}
        </>
      }
    />
  );
}

function SignedOut() {
  const { t } = useTranslation(NS);
  const s = route.useSearch();
  const keeps = useBrowserKeeps();
  const signIn = useSignInHref();
  const shown = useMemo(() => filterKeeps(keeps, s), [keeps, s]);
  const tags = useMemo(() => tagCounts(keeps), [keeps]);
  const filtered = !!(s.q || s.tag || s.status);
  const save = (f: CiteFormat, all: boolean) => {
    const file = exportCitations((all ? keeps : shown).map((k) => k.rec), f);
    saveText(file.text, `rmh-research-kept.${file.ext}`, file.mime);
  };
  return (
    <SheetBody>
      <RemovedNote />
      <Record count={keeps.length} here signIn={signIn} extra={keeps.length > 0} />
      <Part label={t('pp-lib-papers', { defaultValue: 'Papers' })} id="papers" wide={s.view === 'map'}>
        {keeps.length === 0 ? (
          <NoneHere filtered={false} />
        ) : (
          <>
            <Tools s={{ ...s, view: undefined }} here tags={tags} />
            {shown.length === 0 ? (
              <NoneHere filtered={filtered} />
            ) : (
              <Rows label={t('pp-lib-papers', { defaultValue: 'Papers' })}>
                {shown.map((k) => (
                  <BrowserRow key={k.id} keep={k} />
                ))}
              </Rows>
            )}
          </>
        )}
      </Part>
      {keeps.length > 0 ? <ExportPart filtered={filtered} here onSave={save} /> : null}
    </SheetBody>
  );
}

function Shelf() {
  const { t } = useTranslation(NS);
  const s = route.useSearch();
  const list = useInfiniteQuery(libraryInfiniteQueryOptions(s));
  const first = list.data?.pages[0];
  const items = list.data?.pages.flatMap((p) => p.items) ?? [];
  const filtered = !!(s.q || s.tag || s.status);
  const notices = useLibraryNotices(!list.isPending && !list.isError && (first?.total ?? 0) > 0);
  const noticeOf = useMemo(() => new Map((notices.data?.items ?? []).map((n) => [n.workId, n])), [notices.data]);
  const has = (notices.data?.items.length ?? 0) > 0;
  const papersLabel = t('pp-lib-papers', { defaultValue: 'Papers' });
  return (
    <SheetBody>
      <RemovedNote />
      <Record count={first ? first.total : null} here={false} extra={!!first && first.total > 0} />
      {has ? (
        <Part label={t('pp-lib-notices', { defaultValue: 'Notices' })} id="notices">
          <NoticesList data={notices.data} />
        </Part>
      ) : null}
      <Part label={papersLabel} id="papers" wide={s.view === 'map'}>
        {list.isPending ? (
          <Loading />
        ) : list.isError ? (
          <Failed onRetry={() => void list.refetch()}>{t('rr-lbk-error', { defaultValue: 'Your library did not load. Try again.' })}</Failed>
        ) : !first || (first.total === 0 && !filtered && !s.view) ? (
          <NoneHere filtered={false} />
        ) : (
          <>
            <Views s={s} />
            {s.view ? (
              <>
                {first.tags.length ? (
                  <div className="pp-lib-tags" role="group" aria-label={t('rr-lib-tags', { defaultValue: 'Your tags' })}>
                    <span className="pp-lib-label">{t('rr-lib-tags', { defaultValue: 'Your tags' })}</span>
                    <TagChecks s={s} tags={first.tags} />
                  </div>
                ) : null}
                <LibraryConnections tag={s.tag} view={s.view === 'map' ? 'map' : 'lists'} />
              </>
            ) : (
              <>
                <Tools s={s} here={false} tags={first.tags} />
                {items.length === 0 ? (
                  <NoneHere filtered={filtered} />
                ) : (
                  <>
                    <Rows label={papersLabel}>
                      {items.map((item) => (
                        <AccountRow key={item.workId} item={item} notice={noticeOf.get(item.workId)} />
                      ))}
                    </Rows>
                    {list.hasNextPage ? (
                      <div>
                        <Act onClick={() => void list.fetchNextPage()} disabled={list.isFetchingNextPage}>
                          {t('rr-lib-more', { defaultValue: 'Show more' })}
                        </Act>
                      </div>
                    ) : null}
                    <NoticesBasis data={notices.data} failed={notices.isError} />
                  </>
                )}
              </>
            )}
          </>
        )}
      </Part>
      <WatchesPart />
      {first && first.total > 0 ? (
        <ExportPart filtered={!!(s.tag || s.status)} here={false} urls={(f, all) => libraryExportUrl(f, all ? {} : { tag: s.tag, status: s.status })} />
      ) : null}
    </SheetBody>
  );
}

/** The tags as check boxes, for the two connection views (the list's own tools are not shown there). */
function TagChecks({ s, tags }: { s: LibrarySearch; tags: readonly { tag: string; count: number }[] }) {
  const { i18n } = useTranslation(NS);
  const navigate = useNavigate({ from: LIB });
  return (
    <div className="pp-lib-tagrow">
      {tags.map(({ tag, count }) => (
        <Check
          key={tag}
          label={<bdi dir="auto">{tag}</bdi>}
          count={formatFigure(count, i18n.language)}
          checked={s.tag === tag}
          onChange={() => void navigate({ search: (prev: LibrarySearch) => ({ ...prev, tag: prev.tag === tag ? undefined : tag }), replace: true })}
        />
      ))}
    </div>
  );
}

export default function LibraryPage() {
  const { t } = useTranslation(NS);
  const { data: session, isPending } = useSession();
  if (!session) {
    return isPending ? (
      <SheetBody>
        <Record count={null} here={false} />
        <Part label={t('pp-lib-papers', { defaultValue: 'Papers' })} id="papers">
          <Loading />
        </Part>
      </SheetBody>
    ) : (
      <SignedOut />
    );
  }
  return <Shelf />;
}
