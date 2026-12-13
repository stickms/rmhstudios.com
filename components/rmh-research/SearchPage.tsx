/**
 * /rmh-research/search: the ledger. Papers or researchers, from OpenAlex (every field) or PubMed (biomedicine),
 * sorted by relevance, citations or date, narrowed by year, field and open access. Every filter is in the address,
 * so a search is a link. An identifier that resolves (a DOI, a PMID) opens its page instead.
 */
import { useEffect, useRef } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { searchQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { Trail } from './chrome';
import { ArrowIcon } from './icons';
import { useFieldNames } from './labels';
import { LedgerSkeleton, Pager, ResearcherRow, SourceError, WorkRow, YearRuler } from './rows';
import { useArrival } from './arrive';
import { SearchBox } from './SearchBox';
import { useNumber } from './shared';

const route = getRouteApi('/rmh-research/search');

/** The search with one key changed and the page reset (a new filter starts at page one). */
function withKey(s: ResearchSearch, patch: Partial<ResearchSearch>): ResearchSearch {
  const next: ResearchSearch = { ...s, ...patch };
  delete next.page;
  for (const k of Object.keys(next) as (keyof ResearchSearch)[]) if (next[k] === undefined) delete next[k];
  return next;
}

function Filters({ s }: { s: ResearchSearch }) {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const navigate = useNavigate();
  const papers = s.kind !== 'authors';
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
            search={withKey(s, { kind: 'authors', source: undefined, sort: undefined, oa: undefined, from: undefined, to: undefined })}
            className="rr-tab"
            aria-current={!papers ? 'page' : undefined}
          >
            {t('rr-sr-people', { defaultValue: 'Researchers' })}
          </Link>
        </div>
      </div>

      {papers ? (
        <>
          <div className="sr-filter">
            <p className="rr-label" id="sr-source">
              {t('rr-sr-source', { defaultValue: 'Index' })}
            </p>
            <div className="rr-tabs" role="group" aria-labelledby="sr-source">
              <Link to="/rmh-research/search" search={withKey(s, { source: undefined })} className="rr-tab" aria-current={s.source !== 'pubmed' ? 'page' : undefined}>
                OpenAlex
              </Link>
              <Link
                to="/rmh-research/search"
                search={withKey(s, { source: 'pubmed', field: undefined })}
                className="rr-tab"
                aria-current={s.source === 'pubmed' ? 'page' : undefined}
              >
                PubMed
              </Link>
            </div>
          </div>
          <div className="sr-filter">
            <p className="rr-label" id="sr-sort">
              {t('rr-sr-sort', { defaultValue: 'Order' })}
            </p>
            <div className="rr-tabs" role="group" aria-labelledby="sr-sort">
              <Link to="/rmh-research/search" search={withKey(s, { sort: undefined })} className="rr-tab" aria-current={!s.sort ? 'page' : undefined}>
                {t('rr-sr-relevance', { defaultValue: 'Relevance' })}
              </Link>
              <Link to="/rmh-research/search" search={withKey(s, { sort: 'cited' })} className="rr-tab" aria-current={s.sort === 'cited' ? 'page' : undefined}>
                {t('rr-sr-cited', { defaultValue: 'Most cited' })}
              </Link>
              <Link to="/rmh-research/search" search={withKey(s, { sort: 'newest' })} className="rr-tab" aria-current={s.sort === 'newest' ? 'page' : undefined}>
                {t('rr-sr-newest', { defaultValue: 'Newest' })}
              </Link>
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
              void navigate({ to: '/rmh-research/search', search: withKey(s, { from: n('from'), to: n('to') }) });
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
              <input
                type="checkbox"
                checked={s.oa === '1'}
                onChange={(e) => void navigate({ to: '/rmh-research/search', search: withKey(s, { oa: e.target.checked ? '1' : undefined }) })}
              />
              {t('rr-sr-oa', { defaultValue: 'Free to read only' })}
            </label>
          </div>
        </>
      ) : null}

      {s.source !== 'pubmed' ? (
        <div className="sr-filter">
          <label className="rr-field">
            <span className="rr-label">{t('rr-sr-field', { defaultValue: 'Field' })}</span>
            <select
              className="rr-select"
              value={s.field ?? ''}
              onChange={(e) => {
                const v = Number(e.target.value);
                void navigate({ to: '/rmh-research/search', search: withKey(s, { field: v >= 11 && v <= 36 ? v : undefined }) });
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

export default function SearchPage() {
  const { t } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const num = useNumber();
  const q = s.q ?? '';
  const res = useQuery({ ...searchQueryOptions({ ...s, q }), enabled: !!q });
  const arrive = useArrival(!res.isPending);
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
    if (resolved.kind === 'author') void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: resolved.id }, replace: true });
    else void navigate({ to: '/rmh-research/paper/$paperId', params: { paperId: resolved.id }, replace: true });
  }, [resolved, navigate]);

  const data = res.data;
  const pages = data ? Math.min(50, Math.ceil(data.total / data.perPage)) : 0;
  const page = s.page ?? 1;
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
          {data && data.years.length > 1 ? <YearRuler years={data.years} from={s.from} to={s.to} /> : null}
          <details ref={details} className="sr-details">
            <summary className="rr-btn rr-btn--sm sr-details-toggle">{t('rr-sr-filters', { defaultValue: 'Filters' })}</summary>
            <Filters s={s} />
          </details>
        </aside>

        <section aria-live="polite" aria-busy={res.isFetching}>
          {!q ? (
            <Intro />
          ) : res.isPending ? (
            <LedgerSkeleton />
          ) : res.isError ? (
            <SourceError onRetry={() => void res.refetch()} />
          ) : data && data.results.length === 0 ? (
            <div className="rr-empty">
              <p className="rr-empty-title">{t('rr-sr-none', { defaultValue: 'Nothing matched.' })}</p>
              <p className="rr-mute">
                {t('rr-sr-none-help', {
                  defaultValue: 'Fewer words, another spelling, or the other index usually finds it. Filters narrow the search too.',
                })}
              </p>
            </div>
          ) : data ? (
            <>
              <p className="rr-meta sr-count">
                {t('rr-sr-count', { defaultValue: '{{n}} results', n: num(data.total) })}
                {data.source === 'pubmed' ? ` · PubMed` : ' · OpenAlex'}
              </p>
              <ol className={`rr-ledger ${arrive}`} start={(page - 1) * data.perPage + 1}>
                {data.kind === 'works'
                  ? data.results.map((w, i) => <WorkRow key={w.id} work={w} n={(page - 1) * data.perPage + i + 1} max={max} i={i} />)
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
            </>
          ) : null}
        </section>
      </div>
    </div>
  );
}
