/**
 * /rmh-research/library: the signed-in reader's saved papers. A ledger like the rest of the bench, filtered by words,
 * by how far along, and by the reader's own tags, with each paper's note, place and shelf editor, and the whole
 * library (or the filtered part) exported for a reference manager. Signed out, it says what the library is for.
 */
import { useEffect, useId, useState } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useInfiniteQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { formatCitation } from '@/lib/rmh-research/cite';
import { libraryExportUrl } from '@/lib/rmh-research/library-actions';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import { libraryInfiniteQueryOptions } from '@/lib/rmh-research/library.queries';
import type { LibrarySearch } from '@/lib/rmh-research/params';
import { useArrival } from './arrive';
import { Trail } from './chrome';
import { CopyIcon, DownloadIcon, LockIcon, PdfIcon, SearchIcon } from './icons';
import { LedgerSkeleton, SourceError } from './rows';
import { ShelfEditor, useStatusNames, type ReadStatus } from './SaveControl';
import { useNumber } from './shared';

const route = getRouteApi('/rmh-research/library');

function SignedOut() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="rr-wrap lb">
      <header className="rr-pagehead lb-head">
        <Trail steps={[{ label: t('rr-nav-library', { defaultValue: 'Library' }) }]} />
        <p className="rr-label">{t('rr-lib-kicker', { defaultValue: 'Your shelf on the bench' })}</p>
        <h1 className="rr-h1">{t('rr-lib-title', { defaultValue: 'Library' })}</h1>
        <p className="rr-lede">
          {t('rr-lib-lede-out', {
            defaultValue:
              'Save any paper from any field, mark how far along you are, tag it, keep a note, and pick up the PDF at the page you reached. Export it all to BibTeX, RIS or CSL-JSON.',
          })}
        </p>
      </header>
      <div className="rr-lock lb-lock">
        <p>
          <LockIcon className="rr-lock-glyph" /> {t('rr-lib-locked', { defaultValue: 'The library is kept for your account, so it needs you signed in.' })}
        </p>
        <a className="rr-btn rr-btn--primary" href="/login?callbackURL=%2Frmh-research%2Flibrary">
          {t('rr-sign-in', { defaultValue: 'Sign in' })}
        </a>
      </div>
    </div>
  );
}

function Row({ item, n }: { item: SavedWorkView; n: number }) {
  const { t } = useTranslation('c-rmh-research');
  const names = useStatusNames();
  const [open, setOpen] = useState(false);
  const [said, setSaid] = useState('');
  const editor = useId();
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
      <span className="lb-n rr-num" aria-hidden="true">
        {String(n).padStart(2, '0')}
      </span>
      <div className="lb-main">
        <p className="lb-status">
          <span className="lb-status-mark" aria-hidden="true" />
          {names[item.status]}
          {item.lastPage ? <span className="lb-place">{t('rr-lib-place', { defaultValue: 'at p. {{n}}', n: item.lastPage })}</span> : null}
        </p>
        <h2 className="lb-title rr-src">
          <Link to="/rmh-research/paper/$paperId" params={{ paperId: item.workId }}>
            {item.title}
          </Link>
        </h2>
        <p className="lb-by rr-src">{item.authors}</p>
        <p className="rr-meta">{[item.venue, item.year].filter(Boolean).join(' · ')}</p>
        {item.tags.length ? (
          <ul className="rr-chips lb-tags">
            {item.tags.map((tag) => (
              <li key={tag}>
                <Link to="/rmh-research/library" search={(s: LibrarySearch) => ({ ...s, tag })} className="rr-chip rr-src">
                  {tag}
                </Link>
              </li>
            ))}
          </ul>
        ) : null}
        {item.note ? <p className="lb-note rr-src">{item.note}</p> : null}
        {open ? (
          <div className="lb-editor" id={editor}>
            {/* The editor refreshes the whole library after each change, this list included. */}
            <ShelfEditor item={item} onChange={() => undefined} inLibrary />
          </div>
        ) : null}
      </div>
      <div className="lb-actions">
        <Link to="/rmh-research/read/$paperId" params={{ paperId: item.workId }} className="rr-btn rr-btn--sm rr-btn--ink">
          <PdfIcon />
          {item.lastPage ? t('rr-lib-resume', { defaultValue: 'Resume' }) : t('rr-lib-read', { defaultValue: 'Read' })}
        </Link>
        <button type="button" className="rr-btn rr-btn--sm" onClick={() => void copy()}>
          <CopyIcon />
          {t('rr-lib-cite', { defaultValue: 'Copy APA' })}
        </button>
        <button type="button" className="rr-btn rr-btn--sm rr-btn--quiet" aria-expanded={open} aria-controls={editor} onClick={() => setOpen((o) => !o)}>
          {open ? t('rr-lib-done-editing', { defaultValue: 'Done' }) : t('rr-lib-edit', { defaultValue: 'Tags and note' })}
        </button>
        <span className="rr-status" aria-live="polite">
          {said}
        </span>
      </div>
    </li>
  );
}

function Shelf() {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  const names = useStatusNames();
  const s = route.useSearch();
  const navigate = useNavigate({ from: '/rmh-research/library' });
  const [draft, setDraft] = useState(s.q ?? '');
  useEffect(() => setDraft(s.q ?? ''), [s.q]);
  const list = useInfiniteQuery(libraryInfiniteQueryOptions(s));
  const arrive = useArrival(!list.isPending);
  const first = list.data?.pages[0];
  const items = list.data?.pages.flatMap((p) => p.items) ?? [];
  const filtered = !!(s.q || s.tag || s.status);

  const setSearch = (patch: Partial<LibrarySearch>) => void navigate({ search: (prev: LibrarySearch) => ({ ...prev, ...patch }), replace: true });
  const statuses: (ReadStatus | undefined)[] = [undefined, 'to_read', 'reading', 'done'];

  return (
    <div className="rr-wrap lb">
      <header className="rr-pagehead lb-head">
        <Trail steps={[{ label: t('rr-nav-library', { defaultValue: 'Library' }) }]} />
        <div className="lb-head-row">
          <div>
            <p className="rr-label">{t('rr-lib-kicker', { defaultValue: 'Your shelf on the bench' })}</p>
            <h1 className="rr-h1">
              {t('rr-lib-title', { defaultValue: 'Library' })}
              {first ? <span className="lb-count rr-num"> {num(first.total)}</span> : null}
            </h1>
          </div>
          <div className="lb-export" role="group" aria-label={t('rr-lib-export', { defaultValue: 'Export for a reference manager' })}>
            <span className="rr-label">{filtered ? t('rr-lib-export-these', { defaultValue: 'Export these' }) : t('rr-lib-export-all', { defaultValue: 'Export all' })}</span>
            {(['bibtex', 'ris', 'csl-json'] as const).map((f) => (
              <a key={f} className="rr-btn rr-btn--sm" href={libraryExportUrl(f, { tag: s.tag, status: s.status })} download>
                <DownloadIcon />
                {f === 'bibtex' ? 'BibTeX' : f === 'ris' ? 'RIS' : 'CSL-JSON'}
              </a>
            ))}
          </div>
        </div>
      </header>

      <div className="lb-tools">
        <form
          className="lb-find"
          role="search"
          onSubmit={(e) => {
            e.preventDefault();
            setSearch({ q: draft.trim() || undefined });
          }}
        >
          <SearchIcon />
          <label className="rr-vh" htmlFor="lb-q">
            {t('rr-lib-find', { defaultValue: 'Find in your library' })}
          </label>
          <input
            id="lb-q"
            className="lb-find-input field-bare"
            type="search"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => {
              if ((draft.trim() || undefined) !== s.q) setSearch({ q: draft.trim() || undefined });
            }}
            placeholder={t('rr-lib-find-hint', { defaultValue: 'Title, author, journal or note' })}
            maxLength={200}
          />
        </form>
        <nav className="rr-tabs" aria-label={t('rr-lib-status-filter', { defaultValue: 'How far along' })}>
          {statuses.map((st) => (
            <Link
              key={st ?? 'all'}
              to="/rmh-research/library"
              search={(prev: LibrarySearch) => ({ ...prev, status: st })}
              className="rr-tab"
              aria-current={s.status === st ? 'page' : undefined}
              replace
            >
              {st ? names[st] : t('rr-lib-all', { defaultValue: 'All' })}
            </Link>
          ))}
        </nav>
        <label className="lb-sort">
          <span className="rr-vh">{t('rr-lib-sort', { defaultValue: 'Order' })}</span>
          <select className="rr-select" value={s.sort ?? 'updated'} onChange={(e) => setSearch({ sort: e.target.value === 'updated' ? undefined : (e.target.value as LibrarySearch['sort']) })}>
            <option value="updated">{t('rr-lib-sort-updated', { defaultValue: 'Touched most recently' })}</option>
            <option value="added">{t('rr-lib-sort-added', { defaultValue: 'Saved most recently' })}</option>
            <option value="year">{t('rr-lib-sort-year', { defaultValue: 'Newest paper' })}</option>
            <option value="title">{t('rr-lib-sort-title', { defaultValue: 'Title' })}</option>
          </select>
        </label>
      </div>

      {first?.tags.length ? (
        <ul className="rr-chips lb-tagcloud" aria-label={t('rr-lib-tags', { defaultValue: 'Your tags' })}>
          {first.tags.map(({ tag, count }) => (
            <li key={tag}>
              <Link
                to="/rmh-research/library"
                search={(prev: LibrarySearch) => ({ ...prev, tag: prev.tag === tag ? undefined : tag })}
                className="rr-chip rr-src"
                aria-current={s.tag === tag ? 'true' : undefined}
                replace
              >
                {tag} <span className="rr-num">{num(count)}</span>
              </Link>
            </li>
          ))}
        </ul>
      ) : null}

      {list.isPending ? (
        <LedgerSkeleton rows={5} />
      ) : list.isError ? (
        <SourceError onRetry={() => void list.refetch()} />
      ) : items.length === 0 ? (
        <div className="rr-empty">
          <p className="rr-empty-title">
            {filtered ? t('rr-lib-none-match', { defaultValue: 'Nothing here matches.' }) : t('rr-lib-empty', { defaultValue: 'Nothing saved yet.' })}
          </p>
          <p className="rr-mute">
            {filtered
              ? t('rr-lib-none-match-help', { defaultValue: 'Clear a filter, or look for other words.' })
              : t('rr-lib-empty-help', { defaultValue: 'Find a paper and press Save. It lands here with room for tags and a note.' })}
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
      ) : (
        <>
          <ol className={`lb-list ${arrive}`} aria-busy={list.isFetching}>
            {items.map((item, i) => (
              <Row key={item.workId} item={item} n={i + 1} />
            ))}
          </ol>
          {list.hasNextPage ? (
            <div className="lb-more">
              <button type="button" className="rr-btn" onClick={() => void list.fetchNextPage()} disabled={list.isFetchingNextPage}>
                {t('rr-lib-more', { defaultValue: 'Show more' })}
              </button>
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}

export default function LibraryPage() {
  const { data: session, isPending } = useSession();
  if (!session) return isPending ? <div className="rr-wrap lb"><LedgerSkeleton rows={4} /></div> : <SignedOut />;
  return <Shelf />;
}
