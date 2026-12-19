/**
 * /rmh-research/authors/$authorId: a researcher, as OpenAlex holds them, on paper. The placard has the name, the
 * institution as found and the counts; its first act is the r-index (the value when measured, the way to measure it
 * when not), which lives in its own part of the sheet, `id="r-index"`. Parts: the record (identifiers, counts, facts
 * from Wikidata and ROR), the r-index, works and citations by year, topics, fields and places. Their papers are a place
 * of their own (places/WorksPlace.tsx), reached by the act "Papers".
 */
import { Fragment, useEffect } from 'react';
import { getRouteApi, useRouterState } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { HttpError } from '@/lib/http';
import { researcherQueryOptions, rIndexQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Researcher } from '@/lib/rmh-research/scholar/types';
import { Act } from './paper/controls';
import { Bars, Empty, Failed, Loading, Record, Row, Rows, type RecordRow } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig } from './fig';
import { ProfileFacts } from './ProfileFacts';
import { ResearcherFacts } from './ResearcherFacts';
import { RIndexPanel } from './RIndexPanel';

const route = getRouteApi('/rmh-research/authors/$authorId');

function Years({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  if (person.worksByYear.length < 2 && person.citesByYear.length < 2) return null;
  const thisYear = new Date().getUTCFullYear();
  const keep = (list: Researcher['worksByYear']) => list.filter((y) => y.year <= thisYear);
  const works = keep(person.worksByYear);
  const cites = keep(person.citesByYear);
  const series = [
    works.length > 1 ? { name: t('rr-rs-works-by-year', { defaultValue: 'Works' }), values: works.map((y) => ({ label: String(y.year), value: y.count })) } : null,
    cites.length > 1 ? { name: t('rr-rs-cites-by-year', { defaultValue: 'Citations' }), values: cites.map((y) => ({ label: String(y.year), value: y.count })) } : null,
  ].filter((s): s is NonNullable<typeof s> => !!s);
  return (
    <Part label={t('pp-rs-years', { defaultValue: 'By year' })} id="by-year" wide>
      <Bars
        layout="up"
        scale="each"
        series={series}
        unit={t('pp-rs-years-unit', { defaultValue: 'Per year' })}
        labelHeading={t('rr-wk-time-year', { defaultValue: 'Year' })}
        format={fig}
        caption={t('pp-rs-years-caption', {
          defaultValue: 'OpenAlex counts by year. Works and citations are each drawn on their own scale. The latest year is still open.',
        })}
      />
    </Part>
  );
}

function Profile({ person }: { person: Researcher }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const rq = useQuery(rIndexQueryOptions(person.id));
  const measured = rq.data?.state?.status === 'done' ? rq.data.state.r : null;
  const hash = useRouterState({ select: (s) => s.location.hash });
  // The part is drawn once the researcher has arrived, so a link to #r-index (the old function page's address) is
  // scrolled to here, once.
  useEffect(() => {
    if (!hash) return undefined;
    const to = () => document.getElementById(hash)?.scrollIntoView({ block: 'start' });
    to();
    // The facts above it arrive later and push it down: it is scrolled to again while the parts above settle, until
    // the reader takes the page (a wheel, a touch, a key, a click) or six seconds pass.
    const above = document.getElementById('record');
    if (!above || typeof ResizeObserver === 'undefined') return undefined;
    const watch = new ResizeObserver(to);
    watch.observe(above);
    const stop = () => {
      watch.disconnect();
      window.clearTimeout(timer);
      for (const e of ['wheel', 'touchstart', 'keydown', 'pointerdown'] as const) window.removeEventListener(e, stop);
    };
    const timer = window.setTimeout(stop, 6000);
    for (const e of ['wheel', 'touchstart', 'keydown', 'pointerdown'] as const) window.addEventListener(e, stop, { passive: true });
    return stop;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [person.id]);

  const rows: RecordRow[] = [
    { label: 'OpenAlex', value: person.id, copy: person.id },
  ];
  if (person.orcid) {
    rows.push({
      label: 'ORCID',
      value: (
        <a className="pp-link" href={`https://orcid.org/${person.orcid}`} target="_blank" rel="noopener noreferrer">
          {person.orcid}
        </a>
      ),
      copy: person.orcid,
    });
  }
  if (person.alternateNames.length) {
    rows.push({ label: t('pp-rs-also-as', { defaultValue: 'Also written as' }), value: <bdi dir="auto">{person.alternateNames.join('; ')}</bdi> });
  }
  rows.push({ label: t('pp-rs-col-works', { defaultValue: 'Works' }), value: fig(person.works), typed: true });
  rows.push({ label: t('pp-rs-col-citations', { defaultValue: 'Citations' }), value: fig(person.citations), typed: true });
  if (person.h != null) rows.push({ label: t('pp-rs-col-h', { defaultValue: 'H-index' }), value: fig(person.h), typed: true });
  if (person.i10 != null) rows.push({ label: t('pp-rs-col-i10', { defaultValue: 'I10-index' }), value: fig(person.i10), typed: true });

  const topics = person.topics.slice(0, 12);
  // Each figure group is isolated, so right-to-left text cannot reorder the numbers across the separators.
  const typedParts = [
    t('pp-works-count', { defaultValue: '{{n}} works', n: fig(person.works) }),
    t('pp-rs-cited', { defaultValue: 'cited {{n}}', n: fig(person.citations) }),
    person.h != null ? t('pp-rs-h-typed', { defaultValue: 'h {{n}}', n: fig(person.h) }) : null,
  ].filter((x): x is string => !!x);
  const typed = typedParts.map((part, i) => (
    <Fragment key={i}>
      {i ? ' · ' : null}
      <bdi>{part}</bdi>
    </Fragment>
  ));
  const first = (
    <Act primary to="/rmh-research/authors/$authorId" params={{ authorId: person.id }} hash="r-index">
      {measured != null ? t('pp-rs-r-act', { defaultValue: 'r-index {{r}}', r: fig(measured) }) : t('pp-rs-measure-act', { defaultValue: 'Measure the r-index' })}
    </Act>
  );
  const where = person.institutions.length
    ? person.institutions.map((inst, i) => (
        <Fragment key={inst.name}>
          {i ? ' · ' : null}
          <bdi dir="auto">{inst.name}</bdi>
        </Fragment>
      ))
    : null;

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-rs-kind', { defaultValue: 'Researcher' })}
        title={<bdi dir="auto">{person.name}</bdi>}
        lines={where ? [<Fragment key="where">{where}</Fragment>] : undefined}
        typed={typed}
        first={first}
        actions={
          <>
            <Act to="/rmh-research/authors/$authorId/works" params={{ authorId: person.id }}>
              {t('pp-pl-papers-act', { defaultValue: 'Papers' })}
            </Act>
            {person.orcid ? (
              <Act href={`https://orcid.org/${person.orcid}`} external>
                {t('pp-rs-orcid-act', { defaultValue: 'ORCID' })}
              </Act>
            ) : null}
          </>
        }
      />

      <Part label={t('pp-rs-record', { defaultValue: 'Record' })} id="record">
        <Record rows={rows} />
        <ResearcherFacts authorId={person.id} />
      </Part>

      <Part label={t('rr-rp-title', { defaultValue: 'The r-index' })} id="r-index">
        <RIndexPanel authorId={person.id} name={person.name} />
        <p>
          <Act to="/rmh-research/r-index">{t('pp-rs-how', { defaultValue: 'How the r-index is worked out' })}</Act>
        </p>
      </Part>

      <Years person={person} />

      {topics.length ? (
        <Part label={t('rr-wk-topics', { defaultValue: 'Topics' })} id="topics">
          <Rows>
            {topics.map((tp) => (
              <Row key={tp.name}>
                <div className="pp-rs-topic">
                  <Act to="/rmh-research/search" search={{ q: tp.name }}>
                    <bdi dir="auto">{tp.name}</bdi>
                  </Act>
                  <span className="pp-data pp-rs-n">{fig(tp.count)}</span>
                </div>
              </Row>
            ))}
          </Rows>
        </Part>
      ) : null}

      <ProfileFacts person={person} />
    </SheetBody>
  );
}

export default function ResearcherPage() {
  const { t } = useTranslation('c-rmh-research');
  const { authorId } = route.useParams();
  const q = useQuery(researcherQueryOptions(authorId));
  if (q.data) return <Profile person={q.data.researcher} />;
  const kind = t('pp-rs-kind', { defaultValue: 'Researcher' });
  return (
    <SheetBody>
      <SheetRecord kind={kind} title={kind} />
      <Part label={kind}>
        {q.isPending ? (
          <Loading lines={4} />
        ) : q.error instanceof HttpError && q.error.status === 404 ? (
          <Empty
            act={
              <Act to="/rmh-research/authors">{t('pp-rs-all', { defaultValue: 'All researchers' })}</Act>
            }
          >
            {t('rr-rs-missing', { defaultValue: 'OpenAlex does not know this researcher.' })}
          </Empty>
        ) : (
          <Failed onRetry={() => void q.refetch()}>{t('pp-rs-failed', { defaultValue: 'OpenAlex did not answer, so the researcher is missing.' })}</Failed>
        )}
      </Part>
    </SheetBody>
  );
}
