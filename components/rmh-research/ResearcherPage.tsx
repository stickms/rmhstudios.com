/**
 * /rmh-research/authors/$authorId: a researcher, as OpenAlex holds them (kind a, an object). The name, the institution
 * as found and the kind line; Its names (the OpenAlex id, the ORCID and each name variant the index holds, set with
 * ≡); how many works, as witnesses that should agree; the r-index as a function line r( name ) = value; works and
 * citations by year as measured trees; their topics as a measured concept tree; and their works as extension rows.
 * Facts from Wikidata and ROR stay in the apparatus when those know them.
 */
import { useState } from 'react';
import { getRouteApi, Link } from '@tanstack/react-router';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { HttpError } from '@/lib/http';
import { researcherQueryOptions, researcherWorksQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Researcher, YearCount } from '@/lib/rmh-research/scholar/types';
import { Trail } from './chrome';
import { useFig } from './fig';
import { Address, Branch, KindMark, Measure, Same, sectionId, Tree, Witnesses, type Witness } from './notation';
import { ProfileFacts } from './ProfileFacts';
import { ResearcherFacts } from './ResearcherFacts';
import { RIndexPanel } from './RIndexPanel';
import { FieldChip, LedgerSkeleton, Pager, SourceError, WorkRow } from './rows';
import { useArrival } from './arrive';
import { nextUtcMidnight, useLocalTime } from './shared';

const route = getRouteApi('/rmh-research/authors/$authorId');

/** A numbered section: its decimal address in the margin and its heading. */
function Heading({ n, id, title }: { n: string; id: string; title: string }) {
  return (
    <div className="rr-addressed">
      <Address n={n} title={title} />
      <h2 id={id} className="rs-h">
        {title}
      </h2>
    </div>
  );
}

function CopyName({ value }: { value: string }) {
  const { t } = useTranslation('c-rmh-research');
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="rs-word"
      aria-label={t('rr-copy-id', { defaultValue: 'Copy {{id}}', id: value })}
      onClick={() => {
        void navigator.clipboard?.writeText(value).then(() => {
          setDone(true);
          setTimeout(() => setDone(false), 1600);
        });
      }}
    >
      {done ? t('rr-copied', { defaultValue: 'Copied' }) : t('rr-copy', { defaultValue: 'Copy' })}
    </button>
  );
}

/** 1.1 Its names: the OpenAlex id, the ORCID and each name variant the index holds are names of one researcher. */
function ItsNames({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const title = t('rr-wk-names', { defaultValue: 'Its names' });
  const link = (href: string, text: string) => (
    <a className="rr-id" href={href} target="_blank" rel="noopener">
      {text}
    </a>
  );
  const rows: { k: string; left?: string; right: React.ReactNode; copy?: string }[] = [
    { k: 'OpenAlex', right: link(`https://openalex.org/${person.id}`, person.id), copy: person.id },
  ];
  if (person.orcid) rows.push({ k: 'ORCID', left: person.id, right: link(`https://orcid.org/${person.orcid}`, person.orcid), copy: person.orcid });
  for (const alt of person.alternateNames) rows.push({ k: t('rr-rs-written', { defaultValue: 'Written' }), left: person.name, right: <span className="rr-src">{alt}</span> });
  return (
    <section id={sectionId('1.1')} className="rs-panel" aria-labelledby="rs-names-h">
      <Heading n="1.1" id="rs-names-h" title={title} />
      <dl className="rs-names">
        {rows.map((r, i) => (
          <div key={`${r.k}-${i}`} className="rs-nm">
            <dt>{r.k}</dt>
            <dd>{r.left ? <Same of="researcher" left={<span className={r.left === person.id ? 'rr-id' : 'rr-src'}>{r.left}</span>} right={r.right} /> : <bdi dir="ltr">{r.right}</bdi>}</dd>
            {r.copy ? <CopyName value={r.copy} /> : <span />}
          </div>
        ))}
      </dl>
    </section>
  );
}

/** 1.2 How many works: the record's count, the list's count where it was fetched, and the sum of the years. */
function useWorksWitnesses(person: Researcher, readAt: string | null): Witness[] {
  const { t } = useTranslation('c-rmh-research');
  const list = useQuery({ ...researcherWorksQueryOptions(person.id, 1, 'cited'), placeholderData: keepPreviousData });
  const out: Witness[] = [{ siglum: 'A', value: person.works, source: t('rr-rs-wit-a', { defaultValue: 'on the record' }), readAt }];
  if (list.data?.mode === 'full') {
    out.push({
      siglum: 'B',
      value: list.data.total,
      source: t('rr-rs-wit-b', { defaultValue: 'listed' }),
      readAt: list.dataUpdatedAt ? new Date(list.dataUpdatedAt).toISOString() : readAt,
    });
  }
  if (person.worksByYear.length > 0) {
    out.push({ siglum: 'C', value: person.worksByYear.reduce((n, y) => n + y.count, 0), source: t('rr-rs-wit-c', { defaultValue: 'summed by year' }), readAt });
  }
  return out;
}

/** One year tree: a stroke per year, its length the count on this tree's one linear scale; the open year is dashed. */
function YearTree({ id, label, years, unit }: { id: string; label: string; years: readonly YearCount[]; unit: string }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const thisYear = new Date().getUTCFullYear();
  const rows = years.filter((y) => y.year <= thisYear);
  const base = Math.max(1, ...rows.map((y) => y.count));
  return (
    <div className="rs-ytree">
      <h3 id={id} className="rs-h3">
        {label}
      </h3>
      <p className="rs-meta">{t('rr-rs-scale', { defaultValue: 'Up to {{n}} {{unit}} a year, on one linear scale.', n: fig(base), unit })}</p>
      <Tree as="ol" className="rs-tree" lead aria-labelledby={id} draw>
        {rows.map((y, i) => (
          <Branch key={y.year} order={i}>
            <span className="rs-yr rr-num">{y.year}</span>
            <Measure value={y.count} base={base} state={y.year === thisYear ? 'open' : 'counted'} label={`${y.year}`} order={i} />
          </Branch>
        ))}
      </Tree>
    </div>
  );
}

/** 3 Works and citations by year: two measured trees, with a table twin. */
function Years({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const title = t('rr-rs-years', { defaultValue: 'Works and citations by year' });
  if (person.worksByYear.length < 2 && person.citesByYear.length < 2) return null;
  const all = [...new Set([...person.worksByYear.map((y) => y.year), ...person.citesByYear.map((y) => y.year)])].sort((a, b) => a - b);
  const w = new Map(person.worksByYear.map((y) => [y.year, y.count]));
  const c = new Map(person.citesByYear.map((y) => [y.year, y.count]));
  return (
    <section id={sectionId('3')} className="rs-sec" aria-labelledby="rs-years-h">
      <div className="rs-sec__head">
        <Heading n="3" id="rs-years-h" title={title} />
        <p className="rs-lede">{t('rr-rs-years-lede', { defaultValue: 'OpenAlex counts by year. Each tree has its own scale; the dashed year is still open.' })}</p>
      </div>
      <div className="rs-sec__body rs-years">
        {person.worksByYear.length > 1 ? (
          <YearTree id="rs-years-works" label={t('rr-rs-works-by-year', { defaultValue: 'Works' })} years={person.worksByYear} unit={t('rr-unit-works', { defaultValue: 'works' })} />
        ) : null}
        {person.citesByYear.length > 1 ? (
          <YearTree id="rs-years-cites" label={t('rr-rs-cites-by-year', { defaultValue: 'Citations' })} years={person.citesByYear} unit={t('rr-unit-citations', { defaultValue: 'citations' })} />
        ) : null}
        <details className="rs-table">
          <summary>{t('rr-wk-time-table', { defaultValue: 'Years as a table' })}</summary>
          <div className="rs-table__wrap" role="region" tabIndex={0} aria-label={t('rr-wk-time-table', { defaultValue: 'Years as a table' })}>
            <table>
              <thead>
                <tr>
                  <th scope="col">{t('rr-wk-time-year', { defaultValue: 'Year' })}</th>
                  <th scope="col">{t('rr-rs-works-by-year', { defaultValue: 'Works' })}</th>
                  <th scope="col">{t('rr-rs-cites-by-year', { defaultValue: 'Citations' })}</th>
                </tr>
              </thead>
              <tbody>
                {all.map((y) => (
                  <tr key={y}>
                    <th scope="row">{y}</th>
                    <td>{fig(w.get(y) ?? 0)}</td>
                    <td>{fig(c.get(y) ?? 0)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      </div>
    </section>
  );
}

/** 4 Topics: a measured concept tree, each branch a search. */
function Topics({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const title = t('rr-wk-topics', { defaultValue: 'Topics' });
  const rows = person.topics.slice(0, 12);
  if (!rows.length) return null;
  const base = Math.max(1, ...rows.map((x) => x.count));
  return (
    <section id={sectionId('4')} className="rs-sec" aria-labelledby="rs-topics-h">
      <div className="rs-sec__head">
        <Heading n="4" id="rs-topics-h" title={title} />
        <p className="rs-lede">{t('rr-rs-topics-lede', { defaultValue: 'Each opens the works on that topic. Length is how many of their works it holds.' })}</p>
      </div>
      <div className="rs-sec__body">
        <Tree as="ol" className="rs-tree rs-topics" lead draw aria-labelledby="rs-topics-h">
          {rows.map((tp, i) => (
            <Branch key={tp.name} order={i}>
              <Link to="/rmh-research/search" search={{ q: tp.name }} className="rs-topic rr-src">
                {tp.name}
              </Link>
              <Measure value={tp.count} base={base} label={tp.name} order={i} />
            </Branch>
          ))}
        </Tree>
      </div>
    </section>
  );
}

function Works({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  const [sort, setSort] = useState<'cited' | 'newest'>('cited');
  const [page, setPage] = useState(1);
  const list = useQuery({ ...researcherWorksQueryOptions(person.id, page, sort), placeholderData: keepPreviousData });
  const arrive = useArrival(!list.isPending);
  const pages = list.data ? Math.min(50, Math.ceil(list.data.total / list.data.perPage)) : 0;
  const max = Math.max(1, ...(list.data?.results ?? []).map((w) => w.citedBy));
  const title = t('rr-rs-its-works', { defaultValue: 'Its works' });
  return (
    <section id={sectionId('5')} aria-labelledby="rs-works-h" className="rs-sec rs-works">
      <div className="rs-sec__head">
        <Heading n="5" id="rs-works-h" title={title} />
        <div className="rs-sort" role="group" aria-label={t('rr-sr-sort', { defaultValue: 'Order' })}>
          {(['cited', 'newest'] as const).map((s) => (
            <button
              key={s}
              type="button"
              className="rs-word"
              aria-pressed={sort === s}
              onClick={() => {
                setSort(s);
                setPage(1);
              }}
            >
              {s === 'cited' ? t('rr-sr-cited', { defaultValue: 'Most cited' }) : t('rr-sr-newest', { defaultValue: 'Newest' })}
            </button>
          ))}
        </div>
        <p className="rs-meta">{t('rr-rs-order-note', { defaultValue: 'Order changes what comes first, never the number.' })}</p>
      </div>
      <div className="rs-sec__body">
        {list.isPending ? (
          <LedgerSkeleton rows={5} />
        ) : list.isError ? (
          <SourceError onRetry={() => void list.refetch()} />
        ) : (
          <>
            {list.data.mode === 'top' ? (
              <p className="rs-meta" suppressHydrationWarning>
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
                  </button>
                ) : (
                  <span />
                )
              }
            />
          </>
        )}
      </div>
    </section>
  );
}

function Profile({ person, readAt }: { person: Researcher; readAt: string | null }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const witnesses = useWorksWitnesses(person, readAt);
  const countTitle = t('rr-rs-count', { defaultValue: 'How many works' });
  return (
    <>
      <div className="rr-wrap rs-top">
        <div className="rs-band">
          <header className="rs-object">
            <KindMark kind="object" detail={t('rr-rs-kind', { defaultValue: 'researcher' })} />
            {person.fields.length ? (
              <div className="rr-tags rs-fields">
                {person.fields.map((f) => (
                  <FieldChip key={f.id} field={f} link />
                ))}
              </div>
            ) : null}
            <h1 className="rs-name rr-src">{person.name}</h1>
            {person.institutions.length ? <p className="rs-where rr-src">{person.institutions.map((i) => i.name).join(' · ')}</p> : null}
            <dl className="rs-counts">
              <div>
                <dt>{t('rr-unit-citations', { defaultValue: 'citations' })}</dt>
                <dd className="rr-num">{fig(person.citations)}</dd>
              </div>
              <div>
                <dt>h-index</dt>
                <dd className="rr-num">{person.h != null ? fig(person.h) : '–'}</dd>
              </div>
              <div>
                <dt>i10-index</dt>
                <dd className="rr-num">{person.i10 != null ? fig(person.i10) : '–'}</dd>
              </div>
            </dl>
          </header>
          <aside className="rs-apparatus" aria-label={t('rr-rs-apparatus', { defaultValue: 'Names and counts' })}>
            <ItsNames person={person} />
            <section id={sectionId('1.2')} className="rs-panel" aria-labelledby="rs-count-h">
              <Heading n="1.2" id="rs-count-h" title={countTitle} />
              <Witnesses witnesses={witnesses} aria-labelledby="rs-count-h" />
            </section>
            <ResearcherFacts authorId={person.id} />
          </aside>
        </div>
      </div>

      <div className="rr-wrap rs-fn-wrap">
        <RIndexPanel authorId={person.id} name={person.name} />
      </div>

      <div className="rr-wrap rs-below">
        <Years person={person} />
        <Topics person={person} />
        <ProfileFacts person={person} />
        <Works person={person} />
      </div>
    </>
  );
}

export default function ResearcherPage() {
  const { t } = useTranslation('c-rmh-research');
  const { authorId } = route.useParams();
  const q = useQuery(researcherQueryOptions(authorId));
  return (
    <div className="rs">
      {q.isPending ? (
        <div className="rr-wrap rs-top">
          <div className="rr-pagehead">
            <span className="rr-skel" style={{ width: '30%' }} />
            <span className="rr-skel" style={{ width: '60%', height: 48 }} />
          </div>
        </div>
      ) : q.isError ? (
        <div className="rr-wrap rs-top">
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
        </div>
      ) : (
        <Profile person={q.data.researcher} readAt={q.dataUpdatedAt ? new Date(q.dataUpdatedAt).toISOString() : null} />
      )}
    </div>
  );
}
