/**
 * /rmh-research/search: the ledger. Papers or researchers, from one joined list of the open indexes (Crossref,
 * OpenAlex, PubMed, DataCite and arXiv, merged and ranked) or from one index on its own, sorted by relevance,
 * citations or date, narrowed by type, year, field and open access. Every filter is in the address, so a search is a
 * link. An identifier that resolves (a DOI, a PMID) opens its page instead.
 *
 * Slow indexes answer in passes: the first answer lists the sources still answering (`pending`), and the page asks
 * for the next pass until none are left or the third pass has come back. The pass is never in the address.
 */
import { useEffect, useRef, useState } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ResearchSearch, ResearchType } from '@/lib/rmh-research/params';
import { searchQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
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
import type { SearchNotice, WorkSearchResult, WorkSort } from '@/lib/rmh-research/scholar/types';
import { Trail } from './chrome';
import { ArrowIcon } from './icons';
import { useFieldNames } from './labels';
import { paperLink } from './paper-link';
import { LedgerSkeleton, Pager, ResearcherRow, SourceError, WorkRow, YearRuler } from './rows';
import { useArrival } from './arrive';
import { SearchBox } from './SearchBox';
import { nextPass, sameSearch, stillComing as rowsStillComing } from './search-passes';
import { SourcesNote } from './SourcesNote';
import { nextUtcMidnight, useLocalTime, useNumber } from './shared';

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
  const type = typeFor(source, s.type ?? 'any');
  return withKey(s, {
    source: source === 'all' ? undefined : source,
    sort: sort === 'relevance' ? undefined : sort,
    type: type === 'any' ? undefined : type,
    // The field narrows OpenAlex natively and routes the joined list; the other indexes cannot take it.
    field: source === 'all' || source === 'openalex' ? s.field : undefined,
  });
}

function useSortNames(): Record<WorkSort, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    relevance: t('rr-sr-relevance', { defaultValue: 'Relevance' }),
    cited: t('rr-sr-cited', { defaultValue: 'Most cited' }),
    newest: t('rr-sr-newest', { defaultValue: 'Newest' }),
  };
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

function Filters({ s }: { s: ResearchSearch }) {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const sortNames = useSortNames();
  const typeNames = useTypeNames();
  const navigate = useNavigate();
  const papers = s.kind !== 'authors';
  const source: SearchSource = s.source ?? 'all';
  const sort = sortFor(source, s.sort ?? 'relevance');
  const types = TYPES_BY_SOURCE[source];
  const go = (next: ResearchSearch) => void navigate({ to: '/rmh-research/search', search: next });
  return (
    <div className="sr-filters">
      <div className="sr-filter">
        <p className="rr-label" id="sr-kind">
          {t('rr-sr-kind', { defaultValue: 'Looking for' })}
        </p>
        <div className="rr-tabs" role="group" aria-labelledby="sr-kind">
          <Link to="/rmh-research/search" search={withKey(s, { kind: undefined })} className="rr-tab" aria-current={papers ? 'page' : undefined}>
            {t('rr-sr-papers', { defaultValue: 'Papers' })}
          </Link>
          <Link
            to="/rmh-research/search"
            search={withKey(s, { kind: 'authors', source: undefined, type: undefined, sort: undefined, oa: undefined, from: undefined, to: undefined })}
            className="rr-tab"
            aria-current={!papers ? 'page' : undefined}
          >
            {t('rr-sr-people', { defaultValue: 'Researchers' })}
          </Link>
        </div>
      </div>

      {papers ? (
        <>
          <div className="sr-filter sr-selects">
            <label className="rr-field">
              <span className="rr-label">{t('rr-sr-source', { defaultValue: 'Index' })}</span>
              <select className="rr-select" value={source} onChange={(e) => go(withSource(s, e.target.value as SearchSource))}>
                <option value="all">{t('rr-src-all', { defaultValue: 'All indexes' })}</option>
                {INDEX_IDS.map((id) => (
                  <option key={id} value={id}>
                    {SOURCES[id].name}
                  </option>
                ))}
              </select>
            </label>
            {types.length > 1 ? (
              <label className="rr-field">
                <span className="rr-label">{t('rr-sr-type', { defaultValue: 'Type' })}</span>
                <select
                  className="rr-select"
                  value={typeFor(source, s.type ?? 'any')}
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
          </div>
          <div className="sr-filter">
            <p className="rr-label" id="sr-sort">
              {t('rr-sr-sort', { defaultValue: 'Order' })}
            </p>
            <div className="rr-tabs" role="group" aria-labelledby="sr-sort">
              {SORTS_BY_SOURCE[source].map((o) => (
                <Link
                  key={o}
                  to="/rmh-research/search"
                  search={withKey(s, { sort: o === 'relevance' ? undefined : o })}
                  className="rr-tab"
                  aria-current={sort === o ? 'page' : undefined}
                >
                  {sortNames[o]}
                </Link>
              ))}
            </div>
          </div>
          <form
            className="sr-filter sr-years"
            action="/rmh-research/search"
            method="get"
            onSubmit={(e) => {
              e.preventDefault();
              const data = new FormData(e.currentTarget);
              const n = (k: string) => {
                const v = Number(data.get(k));
                return Number.isInteger(v) && v >= 1500 && v <= 2100 ? v : undefined;
              };
              go(withKey(s, { from: n('from'), to: n('to') }));
            }}
          >
            <p className="rr-label">{t('rr-sr-years', { defaultValue: 'Published' })}</p>
            {Object.entries(withKey(s, { from: undefined, to: undefined })).map(([k, v]) => (
              <input key={k} type="hidden" name={k} value={String(v)} />
            ))}
            <div className="sr-years-row">
              <label className="rr-field">
                <span className="rr-field-label">{t('rr-sr-from', { defaultValue: 'From' })}</span>
                <input className="rr-input" name="from" inputMode="numeric" pattern="[0-9]{4}" maxLength={4} defaultValue={s.from ?? ''} placeholder="1990" />
              </label>
              <label className="rr-field">
                <span className="rr-field-label">{t('rr-sr-to', { defaultValue: 'To' })}</span>
                <input className="rr-input" name="to" inputMode="numeric" pattern="[0-9]{4}" maxLength={4} defaultValue={s.to ?? ''} placeholder="2026" />
              </label>
            </div>
            <button type="submit" className="rr-btn rr-btn--sm">
              {t('rr-sr-apply', { defaultValue: 'Apply' })}
            </button>
          </form>
          <div className="sr-filter">
            <label className="rr-check">
              <input type="checkbox" checked={s.oa === '1'} onChange={(e) => go(withKey(s, { oa: e.target.checked ? '1' : undefined }))} />
              {t('rr-sr-oa', { defaultValue: 'Free to read only' })}
            </label>
          </div>
        </>
      ) : null}

      {!papers || source === 'all' || source === 'openalex' ? (
        <div className="sr-filter">
          <label className="rr-field">
            <span className="rr-label">{t('rr-sr-field', { defaultValue: 'Field' })}</span>
            <select
              className="rr-select"
              value={s.field ?? ''}
              onChange={(e) => {
                const v = Number(e.target.value);
                go(withKey(s, { field: v >= 11 && v <= 36 ? v : undefined }));
              }}
            >
              <option value="">{t('rr-sr-any-field', { defaultValue: 'Any field' })}</option>
              {DOMAINS.map((d) => (
                <optgroup key={d.id} label={names.domain(d.id)}>
                  {fieldsInDomain(d.id).map((f) => (
                    <option key={f.id} value={f.id}>
                      {names.field(f.id)}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>
          </label>
        </div>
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
    const k = num(data.sources.filter((r) => r.state === 'ok').length);
    text =
      data.hasMore || data.pending.length > 0
        ? t('rr-sr-count-more', { defaultValue: 'First {{n}} best matches from {{k}} indexes', n, k })
        : t('rr-sr-count-joined', { defaultValue: '{{n}} best matches from {{k}} indexes', n, k });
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
function Notices({ notices, until }: { notices: readonly SearchNotice[]; until: string | null }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  if (!notices.length) return null;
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
  const opts = searchQueryOptions({ ...s, q }, pass);
  const res = useQuery({
    ...opts,
    enabled: !!q,
    // While a later pass is asked, the earlier pass's rows stay up; a new search never shows the last one's rows.
    placeholderData: (prev, prevQuery) => (prevQuery && sameSearch(prevQuery.queryKey, opts.queryKey) ? prev : undefined),
  });
  const answer = res.data?.kind === 'works' ? res.data : null;
  // Sources are still answering: ask the next pass, up to the last one.
  const next = nextPass(answer, pass, res.isPlaceholderData);
  useEffect(() => {
    if (next != null) setPassOf({ key: searchKey, pass: next });
  }, [next, searchKey]);
  // Rows are still coming: the loading ledger shows, never the empty state.
  const stillComing = rowsStillComing(answer);
  const arrive = useArrival(!res.isPending && !stillComing);
  const resolved = res.data?.resolved;
  const details = useRef<HTMLDetailsElement>(null);

  // The filters render folded so a phone sees results first; the desktop rail has room, so it opens them. The rail is
  // its own column, so opening it there moves nothing in the results.
  useEffect(() => {
    if (details.current && window.matchMedia('(min-width: 980px)').matches) details.current.open = true;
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
  const max = data
    ? Math.max(1, ...(data.kind === 'works' ? data.results.map((w) => w.citedBy) : data.results.map((p) => p.citations)))
    : 1;

  return (
    <div className="rr-wrap">
      <header className="rr-pagehead sr-head">
        <Trail steps={[{ label: t('rr-nav-search', { defaultValue: 'Search' }) }]} />
        <h1 className="rr-h1">
          {q ? (
            <>
              <span className="rr-tone">{t('rr-sr-for', { defaultValue: 'Results for' })} </span>
              <span className="rr-src">{q}</span>
            </>
          ) : (
            t('rr-sr-title', { defaultValue: 'Search the index' })
          )}
        </h1>
        <SearchBox initial={q} keep={withKey(s, { q: undefined })} autoFocus={!q} />
      </header>

      <div className="rr-split rr-split--rail sr-body">
        <aside className="sr-rail rr-sticky" aria-label={t('rr-sr-filters', { defaultValue: 'Filters' })}>
          {data && data.years.length > 1 ? (
            <YearRuler
              years={data.years}
              from={s.from}
              to={s.to}
              {...(works?.yearsScope === 'results' ? { caption: t('rr-sr-years-results', { defaultValue: 'Years of these results' }) } : {})}
            />
          ) : null}
          <details ref={details} className="sr-details">
            <summary className="rr-btn rr-btn--sm sr-details-toggle">{t('rr-sr-filters', { defaultValue: 'Filters' })}</summary>
            <Filters s={s} />
          </details>
        </aside>

        <section aria-live="polite" aria-busy={res.isFetching || stillComing}>
          {!q ? (
            <Intro />
          ) : res.isPending || stillComing ? (
            <LedgerSkeleton />
          ) : res.isError ? (
            <SourceError onRetry={() => void res.refetch()} />
          ) : data && data.results.length === 0 ? (
            <>
              <Notices notices={data.notices} until={data.until} />
              <div className="rr-empty">
                <p className="rr-empty-title">{t('rr-sr-none', { defaultValue: 'Nothing matched.' })}</p>
                <p className="rr-mute">
                  {t('rr-sr-none-help-2', {
                    defaultValue: 'Fewer words or another spelling usually finds it. One index on its own, or fewer filters, can help too.',
                  })}
                </p>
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
              <Notices notices={data.notices} until={data.until} />
              <ol className={`rr-ledger ${arrive}`} start={(page - 1) * data.perPage + 1}>
                {data.kind === 'works'
                  ? data.results.map((w, i) => (
                      <WorkRow key={w.id || `${w.title}-${i}`} work={w} n={(page - 1) * data.perPage + i + 1} max={max} i={i} />
                    ))
                  : data.results.map((p, i) => <ResearcherRow key={p.id} person={p} n={(page - 1) * data.perPage + i + 1} max={max} i={i} />)}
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
              {works ? <SourcesNote result={works} /> : null}
            </>
          ) : null}
        </section>
      </div>
    </div>
  );
}
