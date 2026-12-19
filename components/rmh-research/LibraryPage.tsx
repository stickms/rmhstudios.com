/**
 * /rmh-research/library. The list of kept papers is a place on the silo wall (places/LibraryPlace.tsx). The three
 * pages the library opens are leaves, each its own address (`?view=`), held as one readable sheet: how the kept papers
 * connect (lists, then the map) and, last, export with the weekly watches.
 *
 * Signed in, connections and the map read the account's library, and the export is the account's own link. Signed out,
 * the papers are the ones kept in this browser, which have no connections, map or watches: those two views say so, and
 * the export is made in the browser with the same formatters (`cite.ts`).
 */
import { useState, type ReactElement } from 'react';
import type { LibrarySearch } from '@/lib/rmh-research/params';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { CITE_FORMATS, exportCitations, type CiteFormat } from '@/lib/rmh-research/cite';
import { libraryExportUrl } from '@/lib/rmh-research/library-actions';
import { highlightExportUrl } from '@/lib/rmh-research/highlights.contract';
import { libraryInfiniteQueryOptions } from '@/lib/rmh-research/library.queries';
import { watchListOptions } from '@/lib/rmh-research/watches.queries';
import { LibraryConnections } from './LibraryConnections';
import { Act, ActLine, Check, Choice } from './paper/controls';
import { formatFigure } from './paper/figures';
import { Empty, Failed, Loading } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import LibraryPlace, { filterKeeps } from './places/LibraryPlace';
import { useBrowserKeeps, useSignInHref } from './SaveControl';
import { WatchList } from './Watches';

const NS = 'c-rmh-research';
const route = getRouteApi('/rmh-research/library');
const LIB = '/rmh-research/library';
const FORMAT_NAME: Record<CiteFormat, string> = { bibtex: 'BibTeX', ris: 'RIS', 'csl-json': 'CSL-JSON' };

/** A text file saved from the browser. */
function saveText(text: string, name: string, mime: string) {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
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

/** The tags as check boxes, for the two connection views. */
function TagChecks({ tag, tags }: { tag: string | undefined; tags: readonly { tag: string; count: number }[] }) {
  const { i18n } = useTranslation(NS);
  const navigate = useNavigate({ from: LIB });
  return (
    <div className="pp-lib-tagrow">
      {tags.map((x) => (
        <Check
          key={x.tag}
          label={<bdi dir="auto">{x.tag}</bdi>}
          count={formatFigure(x.count, i18n.language)}
          checked={tag === x.tag}
          onChange={() => void navigate({ search: (prev: LibrarySearch) => ({ ...prev, tag: prev.tag === x.tag ? undefined : x.tag }), replace: true })}
        />
      ))}
    </div>
  );
}

type View = 'connections' | 'map' | 'export';

/** One of the library's three own pages, a leaf. */
function LibraryView({ view }: { view: View }) {
  const { t, i18n } = useTranslation(NS);
  const s: LibrarySearch = route.useSearch();
  const { data: session, isPending } = useSession();
  const signedIn = !!session;
  const keeps = useBrowserKeeps();
  const signIn = useSignInHref();
  const list = useInfiniteQuery({ ...libraryInfiniteQueryOptions({ limit: 1 }), enabled: signedIn });
  const first = list.data?.pages[0];
  const title =
    view === 'connections'
      ? t('pp-lib-view-connections', { defaultValue: 'Connections' })
      : view === 'map'
        ? t('pp-lib-view-map', { defaultValue: 'Map' })
        : signedIn
          ? t('pp-pl-lib-export-watches', { defaultValue: 'Export and watches' })
          : t('pp-lib-export', { defaultValue: 'Export' });
  const count = signedIn ? first?.total : isPending ? undefined : keeps.length;
  const n = count === undefined ? null : formatFigure(count, i18n.language);
  const record = (
    <SheetRecord
      kind={t('pp-lib-kind', { defaultValue: 'Library' })}
      title={title}
      typed={n === null ? undefined : signedIn ? t('pp-lib-count', { defaultValue: '{{n}} kept', n }) : t('pp-lib-count-here', { defaultValue: '{{n}} kept in this browser', n })}
    />
  );
  const papers = t('pp-lib-papers', { defaultValue: 'Papers' });

  if (isPending && !signedIn) {
    return (
      <SheetBody>
        {record}
        <Part label={papers}>
          <Loading />
        </Part>
      </SheetBody>
    );
  }
  if (!signedIn) {
    const filtered = !!(s.tag || s.status);
    const shown = filterKeeps(keeps, s);
    if (view !== 'export') {
      return (
        <SheetBody>
          {record}
          <Part label={papers}>
            <Empty act={<Act href={signIn}>{t('pp-lib-signin', { defaultValue: 'Sign in' })}</Act>}>
              {t('pp-pl-lib-needs-account', { defaultValue: 'Connections and the map are made from the papers kept on your account.' })}
            </Empty>
          </Part>
        </SheetBody>
      );
    }
    return (
      <SheetBody>
        {record}
        {keeps.length === 0 ? (
          <Part label={papers}>
            <Empty act={<Act to="/rmh-research/search">{t('rr-nav-search', { defaultValue: 'Search' })}</Act>}>{t('pp-lib-empty', { defaultValue: 'Nothing kept yet.' })}</Empty>
          </Part>
        ) : (
          <ExportPart
            filtered={filtered}
            here
            onSave={(f, all) => {
              const file = exportCitations((all ? keeps : shown).map((k) => k.rec), f);
              saveText(file.text, `rmh-research-kept.${file.ext}`, file.mime);
            }}
          />
        )}
      </SheetBody>
    );
  }

  if (list.isPending) {
    return (
      <SheetBody>
        {record}
        <Part label={papers}>
          <Loading />
        </Part>
      </SheetBody>
    );
  }
  if (list.isError || !first) {
    return (
      <SheetBody>
        {record}
        <Part label={papers}>
          <Failed onRetry={() => void list.refetch()}>{t('rr-lbk-error', { defaultValue: 'Your library did not load. Try again.' })}</Failed>
        </Part>
      </SheetBody>
    );
  }
  if (first.total === 0) {
    return (
      <SheetBody>
        {record}
        <Part label={papers}>
          <Empty act={<Act to="/rmh-research/search">{t('rr-nav-search', { defaultValue: 'Search' })}</Act>}>{t('pp-lib-empty', { defaultValue: 'Nothing kept yet.' })}</Empty>
        </Part>
      </SheetBody>
    );
  }
  if (view === 'export') {
    return (
      <SheetBody>
        {record}
        <ExportPart filtered={!!(s.tag || s.status)} here={false} urls={(f, all) => libraryExportUrl(f, all ? {} : { tag: s.tag, status: s.status })} />
        <WatchesPart />
      </SheetBody>
    );
  }
  return (
    <SheetBody>
      {record}
      <Part label={papers} wide={view === 'map'}>
        {first.tags.length ? (
          <div className="pp-lib-tags" role="group" aria-label={t('rr-lib-tags', { defaultValue: 'Your tags' })}>
            <span className="pp-lib-label">{t('rr-lib-tags', { defaultValue: 'Your tags' })}</span>
            <TagChecks tag={s.tag} tags={first.tags} />
          </div>
        ) : null}
        <LibraryConnections tag={s.tag} view={view === 'map' ? 'map' : 'lists'} />
      </Part>
    </SheetBody>
  );
}

export default function LibraryPage(): ReactElement {
  const s: LibrarySearch = route.useSearch();
  const view = s.view;
  return view ? <LibraryView view={view} /> : <LibraryPlace />;
}
