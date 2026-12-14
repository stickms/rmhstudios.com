/**
 * /rmh-research/authors/$authorId: a researcher, as OpenAlex holds them. Name, institution and fields; the counts
 * OpenAlex keeps (papers, citations, h-index, i10); their papers, most cited or newest; their topics; facts from
 * Wikidata and ROR when those know them; and the r-index, measured on request.
 */
import { useState } from 'react';
import { getRouteApi, Link } from '@tanstack/react-router';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { HttpError } from '@/lib/http';
import { researcherQueryOptions, researcherWorksQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Researcher } from '@/lib/rmh-research/scholar/types';
import { Trail } from './chrome';
import { ArrowIcon, ExternalIcon } from './icons';
import { ResearcherFacts } from './ResearcherFacts';
import { RIndexPanel } from './RIndexPanel';
import { FieldChip, LedgerSkeleton, Pager, SourceError, WorkRow, YearRuler } from './rows';
import { useArrival } from './arrive';
import { nextUtcMidnight, useLocalTime, useNumber } from './shared';

const route = getRouteApi('/rmh-research/authors/$authorId');

function Works({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  const [sort, setSort] = useState<'cited' | 'newest'>('cited');
  const [page, setPage] = useState(1);
  const list = useQuery({ ...researcherWorksQueryOptions(person.id, page, sort), placeholderData: keepPreviousData });
  const arrive = useArrival(!list.isPending);
  const pages = list.data ? Math.min(50, Math.ceil(list.data.total / list.data.perPage)) : 0;
  const max = Math.max(1, ...(list.data?.results ?? []).map((w) => w.citedBy));
  return (
    <section aria-labelledby="rs-works" className="rs-works">
      <header className="rr-listhead">
        <h2 id="rs-works" className="rr-h2">
          {t('rr-rs-works', { defaultValue: 'Papers' })}
        </h2>
        <div className="rr-tabs" role="group" aria-label={t('rr-sr-sort', { defaultValue: 'Order' })}>
          <button type="button" className="rr-tab" aria-pressed={sort === 'cited'} onClick={() => {
              setSort('cited');
              setPage(1);
            }}>
            {t('rr-sr-cited', { defaultValue: 'Most cited' })}
          </button>
          <button type="button" className="rr-tab" aria-pressed={sort === 'newest'} onClick={() => {
              setSort('newest');
              setPage(1);
            }}>
            {t('rr-sr-newest', { defaultValue: 'Newest' })}
          </button>
        </div>
      </header>
      {list.isPending ? (
        <LedgerSkeleton rows={5} />
      ) : list.isError ? (
        <SourceError onRetry={() => void list.refetch()} />
      ) : (
        <>
          {list.data.mode === 'top' ? (
            <p className="rr-meta" suppressHydrationWarning>
              {t('rr-rs-works-top', {
                defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                time: local(list.data.until ?? nextUtcMidnight()),
              })}
            </p>
          ) : null}
          <ol className={`rr-ledger ${arrive}`} aria-busy={list.isFetching}>
            {list.data.results.map((w, i) => (
              <WorkRow key={w.id || `${w.title}-${i}`} work={w} n={(page - 1) * list.data.perPage + i + 1} max={max} i={i} />
            ))}
          </ol>
          <Pager
            page={page}
            pages={pages}
            prev={
              page > 1 ? (
                <button type="button" className="rr-btn" onClick={() => setPage(page - 1)}>
                  {t('rr-prev', { defaultValue: 'Previous' })}
                </button>
              ) : (
                <span />
              )
            }
            next={
              page < pages ? (
                <button type="button" className="rr-btn" onClick={() => setPage(page + 1)}>
                  {t('rr-next', { defaultValue: 'Next' })}
                  <ArrowIcon />
                </button>
              ) : (
                <span />
              )
            }
          />
        </>
      )}
    </section>
  );
}

function Profile({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  return (
    <>
      <header className="rr-pagehead rs-head">
        <Trail steps={[{ label: t('rr-nav-researchers', { defaultValue: 'Researchers' }), to: '/rmh-research/authors' }, { label: person.name }]} />
        <div className="rr-tags">
          {person.fields.map((f) => (
            <FieldChip key={f.id} field={f} link />
          ))}
        </div>
        <h1 className="rr-h1 rr-src">{person.name}</h1>
        {person.institutions.length ? (
          <p className="rr-lede rr-src">{person.institutions.map((i) => i.name).join(' · ')}</p>
        ) : null}
        <dl className="rr-stats rs-stats" style={{ ['--cols' as string]: 4 }}>
          <div className="rr-stat">
            <dt className="rr-label">{t('rr-rs-papers', { defaultValue: 'Papers' })}</dt>
            <dd className="rr-stat-n">{num(person.works)}</dd>
          </div>
          <div className="rr-stat">
            <dt className="rr-label">{t('rr-unit-citations', { defaultValue: 'citations' })}</dt>
            <dd className="rr-stat-n">{num(person.citations)}</dd>
          </div>
          <div className="rr-stat">
            <dt className="rr-label">h-index</dt>
            <dd className="rr-stat-n">{person.h != null ? num(person.h) : '–'}</dd>
          </div>
          <div className="rr-stat">
            <dt className="rr-label">i10-index</dt>
            <dd className="rr-stat-n">{person.i10 != null ? num(person.i10) : '–'}</dd>
          </div>
        </dl>
        <div className="rr-actions">
          {person.orcid ? (
            <a className="rr-btn" href={`https://orcid.org/${person.orcid}`} target="_blank" rel="noopener">
              <ExternalIcon />
              ORCID
            </a>
          ) : null}
          <a className="rr-btn" href={`https://openalex.org/${person.id}`} target="_blank" rel="noopener">
            <ExternalIcon />
            OpenAlex
          </a>
        </div>
      </header>

      <RIndexPanel authorId={person.id} name={person.name} />

      <div className="rr-split rs-body">
        <Works person={person} />
        <aside className="rr-sticky rs-rail">
          {person.citesByYear.length > 1 ? (
            <section className="rr-panel" aria-labelledby="rs-cites">
              <h2 id="rs-cites" className="rr-label">
                {t('rr-rs-cites-year', { defaultValue: 'Citations per year' })}
              </h2>
              <YearRuler years={person.citesByYear} />
            </section>
          ) : null}
          <ResearcherFacts authorId={person.id} />
          {person.topics.length ? (
            <section className="rr-panel" aria-labelledby="rs-topics">
              <h2 id="rs-topics" className="rr-label">
                {t('rr-wk-topics', { defaultValue: 'Topics' })}
              </h2>
              <ul className="rr-chips">
                {person.topics.map((tp) => (
                  <li key={tp.name}>
                    <Link to="/rmh-research/search" search={{ q: tp.name }} className="rr-chip rr-src">
                      {tp.name}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
        </aside>
      </div>
    </>
  );
}

export default function ResearcherPage() {
  const { t } = useTranslation('c-rmh-research');
  const { authorId } = route.useParams();
  const q = useQuery(researcherQueryOptions(authorId));
  return (
    <div className="rr-wrap rs">
      {q.isPending ? (
        <div className="rr-pagehead">
          <span className="rr-skel" style={{ width: '30%' }} />
          <span className="rr-skel" style={{ width: '60%', height: 48 }} />
        </div>
      ) : q.isError ? (
        <div className="rr-pagehead">
          <Trail steps={[{ label: t('rr-nav-researchers', { defaultValue: 'Researchers' }), to: '/rmh-research/authors' }]} />
          {q.error instanceof HttpError && q.error.status === 404 ? (
            <div className="rr-empty">
              <p className="rr-empty-title">{t('rr-rs-missing', { defaultValue: 'OpenAlex does not know this researcher.' })}</p>
            </div>
          ) : (
            <SourceError onRetry={() => void q.refetch()} />
          )}
        </div>
      ) : (
        <Profile person={q.data.researcher} />
      )}
    </div>
  );
}
