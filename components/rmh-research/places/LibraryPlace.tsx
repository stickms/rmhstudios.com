/**
 * /rmh-research/library: the papers the reader keeps, as a place on the silo wall. Each kept paper is a leaf; how far
 * along is three choice sheets, each tag a place of its own, and connections, the map and export are the pages the
 * library opens (LibraryPage.tsx). `libraryPlace` (library-place.ts) makes the `Place` from the data and `PlaceSheet`
 * draws it as the document and publishes it to the room.
 *
 * Signed in, the papers are the account's library, filtered and ordered on the server. Signed out, they are the papers
 * kept in this browser (`lib/rmh-research/browser-keeps.ts`), filtered and ordered here, with one line that offers the
 * sign-in; on sign-in the layout merges them into the library. The address holds the words, tag, how far along and
 * order in both, so Back undoes any of them.
 *
 * What only the document has (the room never shows it, and PlaceSheet does not render it while the room runs): the
 * find box and the order, the notices on kept papers, more papers than the wall holds, and the sign-in line. A paper's
 * tags, note, citation and removal are on the paper's own page.
 */
import { useEffect, useMemo, useState } from 'react';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useInfiniteQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import type { BrowserKeep } from '@/lib/rmh-research/browser-keeps';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import { libraryInfiniteQueryOptions } from '@/lib/rmh-research/library.queries';
import type { LibrarySearch } from '@/lib/rmh-research/params';
import { useFig } from '../fig';
import { leadNotice, NoticesBasis, NoticesList, PaperName, useLibraryNotices } from '../LibraryNotices';
import { Act, Choice, Field } from '../paper/controls';
import { Rows } from '../paper/lists';
import PlaceSheet from '../paper/PlaceSheet';
import { Part } from '../paper/Sheet';
import { useKindWord } from '../RecordChecks';
import { useBrowserKeeps, useSignInHref, useStatusNames } from '../SaveControl';
import { filtered, libraryPlace, LIBRARY, type LibraryItem, type LibraryLoad } from './library-place';

const NS = 'c-rmh-research';
const route = getRouteApi('/rmh-research/library');
/** What one request for the account's library asks for: a little more than the wall holds. */
const PAGE = 40;

function bylineOf(names: readonly string[], more: boolean): string {
  const shown = names.slice(0, 3).join(', ');
  return names.length > 3 || more ? `${shown} et al.` : shown;
}

const meta = (parts: readonly (string | number | null | undefined)[]) => parts.filter((p) => p !== null && p !== undefined && p !== '').join(', ');

function fromAccount(item: SavedWorkView, flag?: string): LibraryItem {
  return { id: item.workId, title: item.title, byline: meta([item.authors, item.year, item.venue]), status: item.status, tags: item.tags, flag };
}

function fromBrowser(k: BrowserKeep): LibraryItem {
  return {
    id: k.id,
    title: k.rec.title,
    byline: meta([bylineOf(k.rec.authors, k.rec.moreAuthors), k.rec.year, k.rec.venue]),
    status: k.status,
    tags: k.tags,
  };
}

/** The same filters and orders the server applies, for the papers kept in this browser. */
export function filterKeeps(keeps: readonly BrowserKeep[], s: ListSearch): BrowserKeep[] {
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
export function tagCounts(keeps: readonly BrowserKeep[]): { tag: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const k of keeps) for (const tag of k.tags) counts.set(tag, (counts.get(tag) ?? 0) + 1);
  return [...counts].map(([tag, count]) => ({ tag, count })).sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag));
}

/** What the list depends on: the words, the tag, how far along and the order (not the page the library opens). */
type ListSearch = Pick<LibrarySearch, 'q' | 'tag' | 'status' | 'sort'>;

type SortWord = 'kept' | 'year' | 'title' | 'changed';
const SORT_OF: Record<SortWord, ListSearch['sort']> = { kept: 'added', year: 'year', title: 'title', changed: undefined };

/** The find box and the order, for the document: the room has neither. */
function FlatTools({ s, here }: { s: ListSearch; here: boolean }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate({ from: LIBRARY });
  const [draft, setDraft] = useState(s.q ?? '');
  useEffect(() => setDraft(s.q ?? ''), [s.q]);
  const setSearch = (patch: Partial<ListSearch>) => void navigate({ search: (prev) => ({ ...prev, ...patch }), replace: true });
  // Kept papers in this browser are in the order they were kept unless asked; the account's own is the order changed.
  const sortNow: SortWord = s.sort === 'year' ? 'year' : s.sort === 'title' ? 'title' : s.sort === 'added' || (here && !s.sort) ? 'kept' : 'changed';
  const sortWords: readonly SortWord[] = here ? ['kept', 'year', 'title'] : ['kept', 'year', 'title', 'changed'];
  const sortName: Record<SortWord, string> = {
    kept: t('pp-lib-sort-kept', { defaultValue: 'Kept' }),
    year: t('pp-lib-sort-year', { defaultValue: 'Year' }),
    title: t('pp-lib-sort-title', { defaultValue: 'Title' }),
    changed: t('pp-lib-sort-changed', { defaultValue: 'Changed' }),
  };
  const to = (patch: Partial<ListSearch>) => ({ to: LIBRARY, search: { ...s, ...patch }, replace: true });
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
      <Choice<SortWord>
        label={t('pp-lib-order', { defaultValue: 'Order' })}
        value={sortNow}
        options={sortWords.map((w) => ({ value: w, label: sortName[w], link: to({ sort: SORT_OF[w] === 'added' && here ? undefined : SORT_OF[w] }) }))}
      />
    </div>
  );
}

export default function LibraryPlace() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const s = route.useSearch();
  const { data: session, isPending } = useSession();
  const signedIn = !!session;
  const names = useStatusNames();
  const kindWord = useKindWord();
  const keeps = useBrowserKeeps();
  const signIn = useSignInHref();

  const list = useInfiniteQuery({ ...libraryInfiniteQueryOptions({ ...s, limit: PAGE }), enabled: signedIn });
  const first = list.data?.pages[0];
  const account = list.data?.pages.flatMap((p) => p.items) ?? [];
  const notices = useLibraryNotices(signedIn && !!first && first.total > 0);
  const flags = useMemo(() => new Map((notices.data?.items ?? []).map((n) => [n.workId, kindWord(leadNotice(n))])), [notices.data, kindWord]);
  const shown = useMemo(() => filterKeeps(keeps, s), [keeps, s]);
  const keptTags = useMemo(() => tagCounts(keeps), [keeps]);

  const load: LibraryLoad = signedIn
    ? list.isPending
      ? { status: 'loading' }
      : list.isError || !first
        ? { status: 'failed' }
        : { status: 'ready', items: account.map((item) => fromAccount(item, flags.get(item.workId))), total: first.total, tags: first.tags }
    : isPending
      ? { status: 'loading' }
      : { status: 'ready', items: shown.map(fromBrowser), total: shown.length, tags: keptTags };

  const place = libraryPlace(s, !signedIn, load, {
    title: t('pp-lib-title', { defaultValue: 'Your library' }),
    lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
    reader: t('pp-nav-reader', { defaultValue: 'Free to read' }),
    statusKind: t('rr-lib-status-filter', { defaultValue: 'How far along' }),
    tagKind: t('rr-lib-tags', { defaultValue: 'Your tags' }),
    page: t('rr-silo-kind-page', { defaultValue: 'Page' }),
    untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
    status: (st) => names[st],
    kept: (n) => t('pp-lib-count', { defaultValue: '{{n}} kept', n: fig(n) }),
    keptHere: (n) => t('pp-lib-count-here', { defaultValue: '{{n}} kept in this browser', n: fig(n) }),
    view: {
      connections: t('pp-lib-view-connections', { defaultValue: 'Connections' }),
      map: t('pp-lib-view-map', { defaultValue: 'Map' }),
      export: signedIn ? t('pp-pl-lib-export-watches', { defaultValue: 'Export and watches' }) : t('pp-lib-export', { defaultValue: 'Export' }),
    },
    none: t('rr-lib-none-match', { defaultValue: 'Nothing here matches.' }),
    empty: t('pp-lib-empty', { defaultValue: 'Nothing kept yet.' }),
    failed: t('rr-lbk-error', { defaultValue: 'Your library did not load. Try again.' }),
  });

  const hasMore = signedIn && list.hasNextPage;
  // The wall holds what fits it; the document lists the rest of what has been read, and asks for more.
  const hung = new Set(place.sheets.map((sheet) => sheet.record.id));
  const rest = load.status === 'ready' ? load.items.filter((item) => !hung.has(`library:paper:${item.id}`)) : [];
  return (
    <PlaceSheet
      place={place}
      kind={t('pp-lib-kind', { defaultValue: 'Library' })}
      listLabel={t('pp-lib-papers', { defaultValue: 'Papers' })}
      retry={() => void list.refetch()}
      extra={
        <>
          {place.state === 'ready' || filtered(s) ? (
            <Part label={t('pp-lib-find-part', { defaultValue: 'Find and order' })}>
              <FlatTools s={s} here={!signedIn} />
              {filtered(s) ? <Act to={LIBRARY}>{t('pp-lib-clear-filters', { defaultValue: 'Clear filters' })}</Act> : null}
            </Part>
          ) : null}
          {rest.length > 0 ? (
            <Part label={t('pp-lib-papers', { defaultValue: 'Papers' })}>
              <Rows>
                {rest.map((item) => (
                  <li key={item.id}>
                    <p className="pp-paper-title">
                      <PaperName id={item.id}>
                        <bdi dir="auto">{item.title}</bdi>
                      </PaperName>
                    </p>
                    {item.byline ? (
                      <p className="pp-paper-authors">
                        <bdi dir="auto">{item.byline}</bdi>
                      </p>
                    ) : null}
                  </li>
                ))}
              </Rows>
            </Part>
          ) : null}
          {hasMore ? (
            <div>
              <Act onClick={() => void list.fetchNextPage()} disabled={list.isFetchingNextPage}>
                {t('rr-lib-more', { defaultValue: 'Show more' })}
              </Act>
            </div>
          ) : null}
          {signedIn && (notices.data?.items.length ?? 0) > 0 ? (
            <Part label={t('pp-lib-notices', { defaultValue: 'Notices' })}>
              <NoticesList data={notices.data} />
            </Part>
          ) : null}
          {signedIn ? <NoticesBasis data={notices.data} failed={notices.isError} /> : null}
          {!signedIn && !isPending ? (
            <p className="pp-lib-note">
              {t('pp-lib-signin-line', { defaultValue: 'Sign in to keep these on your account.' })} <Act href={signIn}>{t('pp-lib-signin', { defaultValue: 'Sign in' })}</Act>
            </p>
          ) : null}
        </>
      }
    />
  );
}
