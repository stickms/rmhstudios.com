/**
 * /rmh-research/search, on the wide sheet. Papers or researchers, from one joined list of the open indexes (Crossref,
 * OpenAlex, PubMed, DataCite and arXiv, merged and ranked) or from one index on its own, sorted by relevance,
 * citations or date, narrowed by type, year, field and open access. Every filter is in the address, so a search is a
 * link. An identifier that resolves (a DOI, a PMID) opens its page instead.
 *
 * The question is the sheet's title, set as a field. The page asks the understood search (`/api/research/find`), which
 * reads the words first: an institution, a person, a lab, years, a type. What it read is the line under the title and
 * each part is a ticked check (`FindRead`), a lab is answered over the papers (`FindLab`), and the filters it applied
 * and counted are the column at the inline start (`FindFilters`). Its `search` is the plain search's own answer, so
 * the rows read the shape they always did. When the understood search fails, the plain search (`/api/research/search`)
 * is asked instead and the page is what it was before.
 *
 * Slow indexes answer in passes: the first answer lists the sources still answering (`pending`), and the page asks
 * for the next pass until none are left or the third pass has come back. The pass is never in the address.
 */
import { useCallback, useEffect, useState } from 'react';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { summaryToCiteRecord } from '@/lib/rmh-research/cite-record';
import { findQueryOptions } from '@/lib/rmh-research/find.queries';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { searchQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { SearchNotice, WorkSummary } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import { CiteThese } from './find-cite';
import { FindFilters } from './find-filters';
import { LabRows, PeopleRows, ResearcherList } from './find-lab';
import { FindNotes, ReadChecks, useReadLine } from './find-read';
import { clearFilters, filterView, labView, namedPeople, readView, withKey } from './find-view';
import { paperLink } from './paper-link';
import { Act, Notice } from './paper/controls';
import { AskField } from './paper/AskField';
import { Empty, Failed, Loading, Pager, PaperRow, Rows } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { KeepButton } from './SaveControl';
import { nextPass, sameSearch, stillComing as rowsStillComing } from './search-passes';
import { SourcesNote } from './SourcesNote';
import { nextUtcMidnight, useListFormat, useLocalTime, useNumber } from './shared';
import { paperTarget, readTarget } from './labels';

const route = getRouteApi('/rmh-research/search');
const SEARCH = '/rmh-research/search';

/** Three questions to start from: names with a year, a DOI, and words. */
const EXAMPLES = ['hinton toronto since 2020', '10.1038/nature14539', 'single-cell atlas of the human retina'];

/** The filters open from 861px, where they have a column of their own; below it they fold above the results. */
function useOpenWhenWide() {
  return useCallback((el: HTMLDetailsElement | null) => {
    if (!el) return;
    const wide = window.matchMedia('(min-width: 861px)');
    const sync = () => {
      if (wide.matches) el.open = true;
    };
    sync();
    wide.addEventListener('change', sync);
    el.addEventListener('toggle', sync);
  }, []);
}

/** What the sources held back, each in a sentence, with the reopening time in the reader's own clock. */
function Notices({ notices, until, top }: { notices: readonly SearchNotice[]; until: string | null; top: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  if (!notices.length && !top) return null;
  const time = local(until ?? nextUtcMidnight());
  const text = (n: SearchNotice) => {
    switch (n) {
      case 'openalex-resting':
        return t('rr-nt-openalex-resting', {
          defaultValue: 'OpenAlex has used today’s allowance. Results come from the other indexes until {{time}}.',
          time,
        });
      case 'openalex-search-resting':
        return t('rr-nt-search-resting', { defaultValue: 'OpenAlex search is resting for today. These are the joined results instead.' });
      case 'depth-limit':
        return t('rr-nt-depth', { defaultValue: 'That is as deep as the joined list goes. One index on its own pages further.' });
      case 'query-not-understood':
        return t('rr-nt-query-syntax', {
          defaultValue: 'This index could not read the query. Check its brackets and quotes, or search all indexes.',
        });
      default:
        return t('rr-nt-people-top', { defaultValue: 'Only the ten closest researchers are shown today. More return after {{time}}.', time });
    }
  };
  return (
    <div className="pp-sr-notes" role="status">
      {top ? (
        <Notice stamp={t('pp-sr-resting', { defaultValue: 'Resting' })}>
          <p suppressHydrationWarning>
            {t('rr-find-top', { defaultValue: 'Only the ten closest titles are shown today. The full list returns after {{time}}.', time })}
          </p>
        </Notice>
      ) : null}
      {notices.map((n) => (
        <Notice key={n}>
          <p suppressHydrationWarning>{text(n)}</p>
        </Notice>
      ))}
    </div>
  );
}

/** A paper's typed line: "2024 · Nature · article · cited by 1,204 · open access · Found in Crossref". */
function useResultLine() {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const list = useListFormat();
  return (w: WorkSummary): string => {
    const known = w.source === 'openalex' || w.citedBySource != null;
    const found = [...new Set((w.found ?? []).map((f) => SOURCES[f.source].name))];
    return [
      w.retracted ? t('rr-row-retracted', { defaultValue: 'Retracted' }) : null,
      w.year ? String(w.year) : null,
      w.venue,
      w.type ? w.type.replace(/[-_]/g, ' ') : null,
      known ? t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(w.citedBy) }) : null,
      w.locations.isOpenAccess ? t('pp-sr-open', { defaultValue: 'open access' }) : null,
      found.length ? t('rr-row-found', { defaultValue: 'Found in {{list}}', list: list(found) }) : null,
    ]
      .filter(Boolean)
      .join(' · ');
  };
}

export default function SearchPage() {
  const { t } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const num = useNumber();
  const list = useListFormat();
  const readLine = useReadLine();
  const resultLine = useResultLine();
  const filtersRef = useOpenWhenWide();
  const q = s.q ?? '';
  // The pass belongs to the search it was asked for, so a new search starts again at pass 0 in the same render.
  const searchKey = JSON.stringify({ ...s, q });
  const [passOf, setPassOf] = useState({ key: searchKey, pass: 0 });
  const pass = passOf.key === searchKey ? passOf.pass : 0;
  const findOpts = findQueryOptions({ ...s, q }, pass);
  const found = useQuery({
    ...findOpts,
    enabled: !!q,
    // While a later pass is asked, the earlier pass's rows stay up; a new search never shows the last one's rows.
    placeholderData: (prev, prevQuery) => (prevQuery && sameSearch(prevQuery.queryKey, findOpts.queryKey) ? prev : undefined),
  });
  // The understood search failed: the plain search answers, and the page is never worse than it was.
  const plainOnly = found.isError;
  const opts = searchQueryOptions({ ...s, q }, pass);
  const plain = useQuery({
    ...opts,
    enabled: !!q && plainOnly,
    placeholderData: (prev, prevQuery) => (prevQuery && sameSearch(prevQuery.queryKey, opts.queryKey) ? prev : undefined),
  });
  const find = plainOnly ? null : (found.data ?? null);
  const res = {
    data: plainOnly ? plain.data : found.data?.search,
    isPending: plainOnly ? plain.isPending : found.isPending,
    isError: plainOnly && plain.isError,
    isFetching: plainOnly ? plain.isFetching : found.isFetching,
    isPlaceholderData: plainOnly ? plain.isPlaceholderData : found.isPlaceholderData,
    refetch: () => void (plainOnly ? plain.refetch() : found.refetch()),
  };
  const answer = res.data?.kind === 'works' ? res.data : null;
  // Sources are still answering: ask the next pass, up to the last one. Only a search by words answers in passes.
  const next = nextPass(!find || find.mode === 'keyword' ? answer : null, pass, res.isPlaceholderData);
  useEffect(() => {
    if (next != null) setPassOf({ key: searchKey, pass: next });
  }, [next, searchKey]);
  // Rows are still coming: the loading state shows, never the empty one.
  const stillComing = rowsStillComing(answer);
  // Rows that replace a loading state fade in once; rows that were there on the first render do not.
  const ready = !res.isPending && !stillComing;
  const [waited, setWaited] = useState(!ready);
  if (!ready && !waited) setWaited(true);
  const arrived = ready && waited;
  const resolved = res.data?.resolved;

  // An identifier that resolved opens its page; the search stays in history behind it.
  useEffect(() => {
    if (!resolved) return;
    if (resolved.kind === 'author') {
      void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: resolved.id }, replace: true });
      return;
    }
    const link = paperLink(resolved.id);
    if (!link) return;
    if (link.kind === 'external') window.location.assign(link.href);
    else void navigate({ to: link.to, params: link.params, replace: true });
  }, [resolved, navigate]);

  const data = res.data;
  const works = answer;
  const page = s.page ?? 1;
  const pages = data ? Math.min(50, Math.max(Math.ceil(data.total / data.perPage), page + (data.hasMore ? 1 : 0))) : 0;
  const start = data ? (page - 1) * data.perPage + 1 : 1;
  const settled = !!data && !res.isPending && !stillComing;
  const read = find && settled ? readView(s, find) : null;
  const lab = find && settled ? labView(find) : null;
  const people = find && settled ? namedPeople(find) : [];
  const filters = find ? filterView(s, find) : null;
  const top = find?.mode === 'top';
  const byWords = !find || find.mode === 'keyword' || find.mode === 'identifier';
  const asking = res.isPending || stillComing;
  const filtersOn = filters?.on ?? 0;
  const anyFilter = filtersOn > 0 || !!(s.type || s.oa || s.from != null || s.to != null || s.field || s.source || s.sort);

  const sortWords = (sort: string | undefined) =>
    sort === 'cited'
      ? t('pp-sr-by-cited', { defaultValue: 'most cited first' })
      : sort === 'newest'
        ? t('pp-sr-by-newest', { defaultValue: 'newest first' })
        : t('pp-sr-by-relevance', { defaultValue: 'by relevance' });
  const count = (() => {
    // Nothing matched: the empty state says so, and a count above it would only repeat it.
    if (!settled || !data || data.results.length === 0) return null;
    const n = num(data.total);
    if (data.kind === 'authors') return t('pp-sr-count-people', { defaultValue_one: '{{n}} researcher', defaultValue: '{{n}} researchers', count: data.total, n });
    const head = works?.exactTotal
      ? t('pp-sr-count', { defaultValue_one: '{{n}} paper', defaultValue: '{{n}} papers', count: data.total, n })
      : t('pp-sr-count-best', { defaultValue_one: '{{n}} best match', defaultValue: '{{n}} best matches', count: data.total, n });
    const where = data.source === 'all' ? null : t('pp-sr-in-source', { defaultValue: 'in {{source}}', source: SOURCES[data.source].name });
    return [head, where, sortWords(works?.sortApplied)].filter(Boolean).join(' · ');
  })();
  const pending = works && works.pending.length > 0 && works.results.length > 0 ? works.pending.map((p) => SOURCES[p].name) : [];
  const typed = count ? (
    <>
      {count}
      {pending.length
        ? ` · ${t('pp-sr-pending', { defaultValue_one: '{{list}} is still answering.', defaultValue: '{{list}} are still answering.', count: pending.length, list: list(pending) })}`
        : ''}
    </>
  ) : null;

  const line = read ? readLine(read) : null;
  const checks = read ? <ReadChecks view={read} /> : null;
  const hasChecks = !!read && read.items.some((it) => (it.status === 'applied' && it.remove) || ((it.status === 'recognised' || it.status === 'suggested') && it.apply));
  const lines = [line, hasChecks ? checks : null].filter((x): x is NonNullable<typeof x> => !!x);
  const title = q ? `${t('rr-sr-for', { defaultValue: 'Results for' })} ${q}` : t('rr-nav-search', { defaultValue: 'Search' });
  const keep = withKey(s, { q: undefined, institution: undefined, author: undefined, venue: undefined, drop: undefined });

  const resultsBody = () => {
    if (asking) return <Loading label={t('rr-sr-wait', { defaultValue: 'Reading the indexes' })} />;
    if (res.isError || !data)
      return <Failed onRetry={() => void res.refetch()}>{t('pp-sr-failed', { defaultValue: 'The indexes did not answer.' })}</Failed>;
    if (data.results.length === 0) {
      return (
        <>
          {/* The joined list's depth notice answers a page past its end; with nothing matched there is no list. */}
          <Notices notices={data.notices.filter((n) => n !== 'depth-limit')} until={data.until} top={top} />
          <Empty
            act={
              anyFilter ? (
                <Act to={SEARCH} search={clearFilters(s, find)}>
                  {t('pp-sr-clear-filters', { defaultValue: 'Clear filters' })}
                </Act>
              ) : undefined
            }
          >
            {t('pp-sr-none-help', { defaultValue: 'Nothing matched. Fewer words, another spelling or fewer filters usually finds it.' })}
          </Empty>
          {works ? <SourcesNote result={works} /> : null}
        </>
      );
    }
    const prev = page > 1 ? { to: SEARCH, search: { ...s, page: page - 1 > 1 ? page - 1 : undefined } } : null;
    const nextLink = page < pages ? { to: SEARCH, search: { ...s, page: page + 1 } } : null;
    return (
      <>
        <Notices notices={data.notices} until={data.until} top={top} />
        {lab || people.length ? (
          <section className="pp-sr-block" aria-labelledby="pp-sr-people-h">
            <h2 className="pp-sr-h" id="pp-sr-people-h">
              {t('rr-sr-people', { defaultValue: 'Researchers' })}
            </h2>
            {lab ? <LabRows lab={lab} people={people} /> : <PeopleRows people={people} />}
          </section>
        ) : null}
        <section className="pp-sr-block" aria-labelledby="pp-sr-rows-h">
          <h2 className="pp-sr-h" id="pp-sr-rows-h">
            {data.kind === 'authors' ? t('rr-sr-people', { defaultValue: 'Researchers' }) : t('rr-sr-papers', { defaultValue: 'Papers' })}
          </h2>
          {data.kind === 'works' ? (
            <Rows ordered>
              {data.results.map((w, i) => (
                <PaperRow
                  key={w.id || `${w.title}-${i}`}
                  n={num(start + i)}
                  title={w.title || t('rr-untitled', { defaultValue: 'Untitled' })}
                  link={paperTarget(w.id, w.locations.landingUrl)}
                  authors={w.authors.map((a) => a.name)}
                  moreAuthors={w.moreAuthors}
                  line={resultLine(w)}
                  read={readTarget(w)}
                  keep={w.id ? <KeepButton workId={w.id} rec={summaryToCiteRecord(w)} /> : null}
                  arrived={arrived}
                />
              ))}
            </Rows>
          ) : (
            <ResearcherList people={data.results} start={start} />
          )}
          <Pager page={page} pages={pages} previous={prev} next={nextLink} />
        </section>
        {data.kind === 'works' ? <CiteThese works={data.results} /> : null}
        {works ? <SourcesNote result={works} /> : null}
      </>
    );
  };

  return (
    <SheetBody>
      <SheetRecord
        kind={t('rr-nav-search', { defaultValue: 'Search' })}
        title={title}
        titleSlot={
          <div className="pp-sr-ask">
            <h1 className="pp-vh">{title}</h1>
            {/* New words are a new question: the names picked and the filters removed for the last one do not carry. */}
            <AskField variant="page" initial={q} keep={keep as Omit<ResearchSearch, 'q' | 'page'>} autoFocus={!q} />
          </div>
        }
        lines={lines}
        typed={typed}
      />
      {read ? <FindNotes view={read} /> : null}

      {!q ? (
        <Part label={t('pp-sr-examples', { defaultValue: 'Try' })}>
          <Rows label={t('pp-sr-examples', { defaultValue: 'Try' })}>
            {EXAMPLES.map((ex) => (
              <li key={ex}>
                <Act to={SEARCH} search={{ q: ex }}>
                  {ex}
                </Act>
              </li>
            ))}
          </Rows>
          <p className="pp-sr-note">{t('pp-sr-ids', { defaultValue: 'A DOI, PMID, arXiv id or ORCID opens its page.' })}</p>
        </Part>
      ) : (
        <div className="pp-sr">
          {data && !asking && !res.isError ? (
            <details ref={filtersRef} className="pp-sr-filters">
              <summary className="pp-sr-summary">
                {filtersOn > 0
                  ? t('pp-sr-filters-on', { defaultValue: 'Filters, {{n}} on', n: num(filtersOn) })
                  : t('rr-sr-filters', { defaultValue: 'Filters' })}
              </summary>
              <FindFilters s={s} find={find} filters={filters} data={works} byWords={byWords} />
            </details>
          ) : (
            <div className="pp-sr-filters" />
          )}
          <div className="pp-sr-results" aria-live="polite" aria-busy={res.isFetching || stillComing}>
            {resultsBody()}
          </div>
        </div>
      )}
    </SheetBody>
  );
}
