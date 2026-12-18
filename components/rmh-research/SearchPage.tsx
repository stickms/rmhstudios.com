/**
 * /rmh-research/search: the ledger. Papers or researchers, from one joined list of the open indexes (Crossref,
 * OpenAlex, PubMed, DataCite and arXiv, merged and ranked) or from one index on its own, sorted by relevance,
 * citations or date, narrowed by type, year, field and open access. Every filter is in the address, so a search is a
 * link. An identifier that resolves (a DOI, a PMID) opens its page instead.
 *
 * The page asks the understood search (`/api/research/find`), which reads the words first: an institution, a person,
 * a lab, years, a type. What it read is the line under the heading (`FindRead`), a lab is answered over the papers
 * (`FindLab`), and the filters it applied and counted are the lists in the side column (`FindFilters`). Its `search`
 * is the plain search's own answer, so everything below reads the shape it always did. When the understood search
 * fails, the plain search (`/api/research/search`) is asked instead and the page is what it was before.
 *
 * Slow indexes answer in passes: the first answer lists the sources still answering (`pending`), and the page asks
 * for the next pass until none are left or the third pass has come back. The pass is never in the address.
 */
import { useCallback, useEffect, useState } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { AppliedFilters } from '@/lib/rmh-research/find.contract';
import { findQueryOptions } from '@/lib/rmh-research/find.queries';
import type { ResearchSearch, ResearchType } from '@/lib/rmh-research/params';
import { searchQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { conditionsOf, dropCondition, type Condition } from '@/lib/rmh-research/compose';
import {
  INDEX_IDS,
  SORTS_BY_SOURCE,
  SOURCES,
  sortFor,
  TYPES_BY_SOURCE,
  typeFor,
  type SearchSource,
  type TypeFilter,
} from '@/lib/rmh-research/scholar/sources';
import type { SearchNotice, WorkSearchResult } from '@/lib/rmh-research/scholar/types';
import { ArrowIcon } from './icons';
import { paperLink } from './paper-link';
import { LedgerSkeleton, Pager, ResearcherRow, SourceError, WorkRow } from './rows';
import { useArrival } from './arrive';
import { Composer } from './Composer';
import { FindFilters } from './find-filters';
import { FindLab, FindPeople } from './find-lab';
import { FindRead, useSortNames } from './find-read';
import { filterView, labView, namedPeople, readView, sortsFor, sortSearch, yearsSearch } from './find-view';
import { KindMark } from './notation';
import { CiteThese, PageIndex } from './PageIndex';
import { YearCondition } from './YearCondition';
import { nextPass, sameSearch, stillComing as rowsStillComing } from './search-passes';
import { SourcesNote } from './SourcesNote';
import { nextUtcMidnight, useLocalTime, useNumber } from './shared';
import { Plate } from './Plate';

const route = getRouteApi('/rmh-research/search');

/** The search with one key changed and the page reset (a new filter starts at page one). */
function withKey(s: ResearchSearch, patch: Partial<ResearchSearch>): ResearchSearch {
  const next: ResearchSearch = { ...s, ...patch };
  delete next.page;
  for (const k of Object.keys(next) as (keyof ResearchSearch)[]) if (next[k] === undefined) delete next[k];
  return next;
}

/** The search after a new index is picked: sorts, types and the field it cannot serve are dropped. */
function withSource(s: ResearchSearch, source: SearchSource): ResearchSearch {
  const sort = sortFor(source, s.sort ?? 'relevance');
  // Reviews are filtered only where OpenAlex answers.
  const type = s.type === 'review' ? (source === 'openalex' ? 'review' : 'any') : typeFor(source, s.type ?? 'any');
  return withKey(s, {
    source: source === 'all' ? undefined : source,
    sort: sort === 'relevance' ? undefined : sort,
    type: type === 'any' ? undefined : type,
    // The field narrows OpenAlex natively and routes the joined list; the other indexes cannot take it.
    field: source === 'all' || source === 'openalex' ? s.field : undefined,
  });
}

function useTypeNames(): Record<TypeFilter, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    any: t('rr-type-any', { defaultValue: 'Any type' }),
    article: t('rr-type-article', { defaultValue: 'Articles' }),
    preprint: t('rr-type-preprint', { defaultValue: 'Preprints' }),
    book: t('rr-type-book', { defaultValue: 'Books' }),
    dataset: t('rr-type-dataset', { defaultValue: 'Datasets' }),
    software: t('rr-type-software', { defaultValue: 'Software' }),
  };
}

/** One radio group: labels that read as words, a hidden radio each, the choice made by navigating. */
function Choice<T extends string>({
  name,
  legend,
  value,
  options,
  onPick,
}: {
  name: string;
  legend: string;
  value: T;
  options: readonly { id: T; label: string }[];
  onPick: (v: T) => void;
}) {
  return (
    <fieldset className="sr-choice">
      <legend className="sr-legend">{legend}</legend>
      <div className="sr-choice-in">
        {options.map((o) => (
          <label key={o.id} className="sr-opt" data-on={value === o.id ? '' : undefined}>
            <input type="radio" name={name} value={o.id} checked={value === o.id} onChange={() => onPick(o.id)} />
            <span>{o.label}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/**
 * Order, source and kind, as the prototype's three groups. The kind and the order are the reader's, in the address.
 * With an understood answer the order shown is the one applied (`filters`), which the words may have set, and the
 * index is offered only for a search by words: a list filtered by a researcher or an institution is OpenAlex's.
 */
function Controls({ s, filters, byWords }: { s: ResearchSearch; filters: AppliedFilters | null; byWords: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const sortNames = useSortNames();
  const typeNames = useTypeNames();
  const navigate = useNavigate();
  const papers = s.kind !== 'authors';
  const source: SearchSource = filters?.source ?? s.source ?? 'all';
  const sort = filters ? filters.sort : sortFor(source, s.sort ?? 'relevance');
  const sorts = filters ? sortsFor(filters) : SORTS_BY_SOURCE[source];
  const types = TYPES_BY_SOURCE[source];
  const go = (next: ResearchSearch) => void navigate({ to: '/rmh-research/search', search: next });
  return (
    <div className="sr-controls">
      <Choice
        name="sr-kind"
        legend={t('rr-sr-kind-2', { defaultValue: 'Looking for' })}
        value={papers ? 'works' : 'authors'}
        options={[
          { id: 'works', label: t('rr-sr-papers', { defaultValue: 'Papers' }) },
          { id: 'authors', label: t('rr-sr-people', { defaultValue: 'Researchers' }) },
        ]}
        onPick={(v) =>
          go(
            v === 'works'
              ? withKey(s, { kind: undefined })
              : withKey(s, {
                  kind: 'authors',
                  source: undefined,
                  type: undefined,
                  sort: undefined,
                  oa: undefined,
                  from: undefined,
                  to: undefined,
                  institution: undefined,
                  author: undefined,
                  venue: undefined,
                  drop: undefined,
                }),
          )
        }
      />
      {papers ? (
        <>
          <Choice
            name="sr-sort"
            legend={t('rr-sr-sort-2', { defaultValue: 'Ordered by' })}
            value={sort}
            options={sorts.map((o) => ({ id: o, label: sortNames[o] }))}
            onPick={(o) => go(filters ? sortSearch(s, filters, o) : withKey(s, { sort: o === 'relevance' ? undefined : o }))}
          />
          {byWords ? (
          <details className="sr-src">
            <summary className="sr-legend">{t('rr-sr-source-2', { defaultValue: 'Read from' })}</summary>
            <Choice
              name="sr-source"
              legend={t('rr-sr-source-2', { defaultValue: 'Read from' })}
              value={source}
              options={[{ id: 'all' as SearchSource, label: t('rr-src-all', { defaultValue: 'All indexes' }) }, ...INDEX_IDS.map((id) => ({ id: id as SearchSource, label: SOURCES[id].name }))]}
              onPick={(v) => go(withSource(s, v))}
            />
          </details>
          ) : null}
          {/* The understood search lists the types with their counts beside the results; this is the plain search's. */}
          {!filters && types.length > 1 ? (
            <label className="rr-field sr-type">
              <span className="sr-legend">{t('rr-sr-type', { defaultValue: 'Type' })}</span>
              <select
                className="rr-select"
                value={s.type === 'review' ? 'any' : typeFor(source, s.type ?? 'any')}
                onChange={(e) => {
                  const v = e.target.value as TypeFilter;
                  go(withKey(s, { type: v === 'any' ? undefined : (v as ResearchType) }));
                }}
              >
                {types.map((ty) => (
                  <option key={ty} value={ty}>
                    {typeNames[ty]}
                  </option>
                ))}
              </select>
            </label>
          ) : null}
        </>
      ) : null}
    </div>
  );
}

function Intro() {
  const { t } = useTranslation('c-rmh-research');
  const rows = [
    { k: t('rr-sr-intro-words', { defaultValue: 'Words' }), v: 'single-cell atlas of the human retina' },
    { k: 'DOI', v: '10.1038/nature14539' },
    { k: 'PMID', v: 'PMID 32015507' },
    { k: 'arXiv', v: '1706.03762' },
    { k: 'ORCID', v: '0000-0001-9161-999X' },
  ];
  return (
    <div className="sr-intro">
      <h2 className="rr-h3">{t('rr-sr-intro-title', { defaultValue: 'What you can search for' })}</h2>
      <dl className="rr-kv">
        {rows.map((r) => (
          <div key={r.k} className="sr-intro-row">
            <dt>{r.k}</dt>
            <dd>
              <Link to="/rmh-research/search" search={{ q: r.v }} className="rr-link rr-id">
                {r.v}
              </Link>
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

/** The line over the results: how many, from where, and how sure that count is. */
function CountLine({ data }: { data: WorkSearchResult }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  const n = num(data.total);
  let text: string;
  if (data.source === 'all') {
    const answered = data.sources.filter((r) => r.state === 'ok').length;
    const k = num(answered);
    const more = data.hasMore || data.pending.length > 0;
    if (answered === 1) {
      text = more
        ? t('rr-sr-count-more-one', { defaultValue: 'First {{n}} best matches from one index', n })
        : t('rr-sr-count-joined-one', { defaultValue: '{{n}} best matches from one index', n });
    } else {
      text = more
        ? t('rr-sr-count-more', { defaultValue: 'First {{n}} best matches from {{k}} indexes', n, k })
        : t('rr-sr-count-joined', { defaultValue: '{{n}} best matches from {{k}} indexes', n, k });
    }
  } else if (data.source === 'crossref') {
    // Crossref counts every record sharing any one word, so its count says so.
    text = t('rr-sr-count-anyword', { defaultValue: '{{n}} records match at least one word', n });
  } else {
    text = t('rr-sr-count-in', { defaultValue: '{{n}} results in {{source}}', n, source: SOURCES[data.source].name });
  }
  return (
    <p className="rr-meta sr-count">
      {text}
      {data.source === 'all' && data.sortApplied === 'cited' ? (
        <> {t('rr-sr-cited-note', { defaultValue: 'The most cited of the best matches.' })}</>
      ) : null}
    </p>
  );
}

/** What the sources held back, each in a sentence, with the reopening time in the reader's own clock. */
function Notices({ notices, until, top = false }: { notices: readonly SearchNotice[]; until: string | null; top?: boolean }) {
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
    <div className="rr-meta sr-notices" role="status">
      {top ? (
        <p suppressHydrationWarning>
          {t('rr-find-top', { defaultValue: 'Only the ten closest titles are shown today. The full list returns after {{time}}.', time })}
        </p>
      ) : null}
      {notices.map((n) => (
        <p key={n} suppressHydrationWarning>
          {text(n)}
        </p>
      ))}
    </div>
  );
}

export default function SearchPage() {
  const { t } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const num = useNumber();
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
  // Rows are still coming: the loading ledger shows, never the empty state.
  const stillComing = rowsStillComing(answer);
  const arrive = useArrival(!res.isPending && !stillComing);
  const resolved = res.data?.resolved;
  // The filters render folded so a phone sees results first; the desktop rail has room, so it opens them. The rail is
  // its own column, so opening it there moves nothing in the results. Each opens once, when it is first drawn (a
  // search made from the empty page draws them after the page mounted), and stays as the reader leaves it after.
  const details = useCallback((el: HTMLDetailsElement | null) => {
    if (el && window.matchMedia('(min-width: 980px)').matches) el.open = true;
  }, []);
  const ctl = useCallback((el: HTMLDetailsElement | null) => {
    if (!el || !window.matchMedia('(min-width: 640px)').matches) return;
    el.open = true;
    el.querySelectorAll('details').forEach((d) => (d.open = true));
  }, []);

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
    else if (link.to === '/rmh-research/paper/doi/$') void navigate({ to: link.to, params: link.params, replace: true });
    else void navigate({ to: link.to, params: link.params, replace: true });
  }, [resolved, navigate]);

  const data = res.data;
  const works = answer;
  const page = s.page ?? 1;
  const pages = data ? Math.min(50, Math.max(Math.ceil(data.total / data.perPage), page + (data.hasMore ? 1 : 0))) : 0;
  const start = data ? (page - 1) * data.perPage + 1 : 1;
  const conditions = conditionsOf(s);
  const narrowest: Condition | undefined = [...conditions].reverse().find((c) => c.kind !== 'about');
  const hidden: Record<string, string> = {};
  for (const [k, v] of Object.entries(withKey(s, { from: undefined, to: undefined }))) hidden[k] = String(v);
  const exact = !!works && works.exactTotal;
  const settled = !!data && !res.isPending && !stillComing;
  const heading = !q
    ? t('rr-sr-title', { defaultValue: 'Search the index' })
    : !settled || !data
      ? t('rr-sr-wait', { defaultValue: 'Reading the indexes' })
      : data.kind === 'authors' || !exact
        ? t('rr-sr-best-n', { defaultValue: '{{n}} best matches', n: num(data.total) })
        : t('rr-sr-fall-n', { defaultValue: '{{n}} works fall under it', n: num(data.total) });
  const asideOn = !!works && settled && works.results.length > 0;
  const read = find && settled ? readView(s, find) : null;
  const lab = find && settled ? labView(find) : null;
  const people = find && settled ? namedPeople(find) : [];
  const filters = find ? filterView(s, find) : null;
  const top = find?.mode === 'top';
  const yearList = filters ? filters.years.values : (data?.years ?? []);
  const yearFrom = find ? (find.filters.from ?? undefined) : s.from;
  const yearTo = find ? (find.filters.to ?? undefined) : s.to;

  return (
    <div className="sr">
      <header className="sr-band">
        <div className="sr-band-in">
          <KindMark kind="concept" detail={t('rr-nav-search', { defaultValue: 'Search' })} className="sr-kind-mark" />
          <h1 className="rr-vh">
            {q ? `${t('rr-sr-for', { defaultValue: 'Results for' })} ${q}` : t('rr-sr-title', { defaultValue: 'Search the index' })}
          </h1>
          {/* New words are a new question: the names picked and the filters removed for the last one do not carry. */}
          <Composer
            variant="search"
            initial={q}
            keep={withKey(s, { q: undefined, institution: undefined, author: undefined, venue: undefined, drop: undefined })}
            autoFocus={!q}
          />
        </div>
      </header>
      <div className="sr-rule" aria-hidden="true" />

      <div className="sr-grid">
        <section className="sr-main" aria-live="polite" aria-busy={res.isFetching || stillComing}>
          <h2 className="sr-n" data-rr-judge={q && settled && data ? heading : undefined}>
            {heading}
          </h2>
          {read ? <FindRead view={read} /> : null}
          {q ? (
            <details ref={ctl} className="sr-ctl">
              <summary className="rr-btn rr-btn--sm sr-ctl-toggle">{t('rr-sr-ctl-toggle', { defaultValue: 'Order and index' })}</summary>
              <Controls s={s} filters={find?.filters ?? null} byWords={!find || find.mode === 'keyword' || find.mode === 'identifier'} />
            </details>
          ) : null}
          {lab ? <FindLab lab={lab} /> : null}
          {/* Namesakes of a lab's head come after its papers; a researcher the question names comes before them. */}
          {lab ? null : <FindPeople people={people} />}
          {!q ? (
            <Intro />
          ) : res.isPending || stillComing ? (
            <LedgerSkeleton />
          ) : res.isError ? (
            <SourceError onRetry={() => void res.refetch()} />
          ) : data && data.results.length === 0 ? (
            <>
              <Notices notices={data.notices} until={data.until} top={top} />
              <div className="rr-empty">
                <p className="rr-empty-title">{t('rr-sr-none', { defaultValue: 'Nothing matched.' })}</p>
                <p className="rr-mute">
                  {t('rr-sr-none-help-2', {
                    defaultValue: 'Fewer words or another spelling usually finds it. One index on its own, or fewer filters, can help too.',
                  })}
                </p>
                {narrowest ? (
                  <Link to="/rmh-research/search" search={dropCondition(s, narrowest)} className="rr-btn">
                    {t('rr-sr-drop-narrow', { defaultValue: 'Drop the last condition' })}
                  </Link>
                ) : null}
              </div>
              {works ? <SourcesNote result={works} /> : null}
            </>
          ) : data ? (
            <>
              {works ? (
                <CountLine data={works} />
              ) : (
                <p className="rr-meta sr-count">{t('rr-sr-count', { defaultValue: '{{n}} results', n: num(data.total) })}</p>
              )}
              <p className="rr-meta sr-count">{t('rr-sr-order-note', { defaultValue: 'Order changes what comes first, never the number.' })}</p>
              <Notices notices={data.notices} until={data.until} top={top} />
              <ol className={`rr-xrows ${arrive}`} start={start}>
                {data.kind === 'works'
                  ? data.results.map((w, i) => <WorkRow key={w.id || `${w.title}-${i}`} work={w} n={start + i} i={i} />)
                  : data.results.map((p, i) => <ResearcherRow key={p.id} person={p} n={start + i} i={i} />)}
              </ol>
              <Pager
                page={page}
                pages={pages}
                prev={
                  page > 1 ? (
                    <Link to="/rmh-research/search" search={{ ...s, page: page - 1 > 1 ? page - 1 : undefined }} className="rr-btn">
                      {t('rr-prev', { defaultValue: 'Previous' })}
                    </Link>
                  ) : (
                    <span />
                  )
                }
                next={
                  page < pages ? (
                    <Link to="/rmh-research/search" search={{ ...s, page: page + 1 }} className="rr-btn">
                      {t('rr-next', { defaultValue: 'Next' })}
                      <ArrowIcon />
                    </Link>
                  ) : (
                    <span />
                  )
                }
              />
              {lab ? <FindPeople people={people} /> : null}
              {works ? <SourcesNote result={works} /> : null}
            </>
          ) : null}
        </section>

        <Plate placement="search" className="sr-plate" />

        {q && s.kind !== 'authors' && data && data.kind === 'works' ? (
          <aside className="sr-aside" data-filters={filters ? '' : undefined} aria-label={t('rr-sr-aside', { defaultValue: 'About these results' })}>
            <details ref={details} className="sr-fold">
              <summary className="rr-btn rr-btn--sm sr-fold-toggle">
                {!filters
                  ? t('rr-sr-aside-toggle', { defaultValue: 'Years and index' })
                  : filters.on > 0
                    ? t('rr-find-filters-on', { defaultValue: 'Filters ({{n}})', n: num(filters.on) })
                    : t('rr-sr-filters', { defaultValue: 'Filters' })}
              </summary>
              <div className="sr-aside-in">
                {yearList.length > 1 || yearFrom != null || yearTo != null ? (
                  <YearCondition
                    key={`${yearFrom ?? ''}-${yearTo ?? ''}`}
                    years={yearList}
                    from={yearFrom}
                    to={yearTo}
                    scope={filters ? filters.years.scope : works?.yearsScope === 'results' ? 'results' : 'index'}
                    what={find && find.filters.q ? find.filters.q : q}
                    hidden={hidden}
                    onApply={(from, to) =>
                      void navigate({ to: '/rmh-research/search', search: find ? yearsSearch(s, find.filters, from, to) : withKey(s, { from, to }) })
                    }
                  />
                ) : null}
                {filters ? <FindFilters groups={filters.groups} /> : null}
                {asideOn && works ? (
                  <>
                    <PageIndex works={works.results} start={start} />
                    <CiteThese works={works.results} />
                  </>
                ) : null}
              </div>
            </details>
          </aside>
        ) : null}
      </div>
    </div>
  );
}
