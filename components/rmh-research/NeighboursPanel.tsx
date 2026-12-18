/**
 * Related papers (PR3 F5), for members. OpenAlex's related list, each row checked against this paper: the references
 * they share, a direct citation either way, the same topic or another field. On request, the papers most often cited
 * alongside it. The reason each paper is listed is its typed line. Nothing is fetched until the part comes near the
 * screen, and never for a signed-out reader, who is offered sign-in.
 */
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import {
  COCITED_CITERS,
  COSCI_MEMBER_CREDITS_PER_DAY,
  type ExplainedRow,
  type NeighboursResponse,
  type Signal,
  type SourceStatus,
  type Strand,
} from '@/lib/rmh-research/cosci.contract';
import { neighboursQueryOptions } from '@/lib/rmh-research/cosci.queries';
import { useFig } from './fig';
import { paperTarget } from './paper-link';
import { Act } from './paper/controls';
import { Failed, Loading, PaperRow, Rows } from './paper/lists';
import { Part } from './paper/Sheet';
import { useSignInHref } from './SaveControl';
import { useNearView } from './work-data';

const NS = 'c-rmh-research';

function useDay() {
  const { i18n } = useTranslation(NS);
  return (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }).format(new Date(iso));
}

function useTime() {
  const { i18n } = useTranslation(NS);
  return (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZone: 'UTC', timeZoneName: 'short' }).format(
      new Date(iso),
    );
}

function useSignalWord() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  return (s: Signal): string => {
    switch (s.kind) {
      case 'related':
        return t('rr-sig-related', { defaultValue: 'OpenAlex lists it as related' });
      case 'shared-refs':
        return t('rr-sig-shared-refs', { defaultValue: 'References in common {{n}} of {{of}}', n: fig(s.n), of: fig(s.of) });
      case 'cites-seed':
        return t('rr-sig-cites-seed', { defaultValue: 'Cites this paper' });
      case 'cited-by-seed':
        return t('rr-sig-cited-by-seed', { defaultValue: 'Cited by this paper' });
      case 'cocited':
        return t('rr-sig-cocited', {
          defaultValue: 'Cited alongside it by {{n}} of the {{among}} most cited papers that cite it',
          n: fig(s.n),
          among: fig(s.among),
        });
      case 'same-topic':
        return t('rr-sig-same-topic', { defaultValue: 'Same topic. {{topic}}', topic: s.topic });
      case 'other-field':
        return t('rr-sig-other-field', { defaultValue: 'Another field. {{field}}', field: s.field });
      case 'retracted':
        return t('rr-sig-retracted', { defaultValue: 'Retracted' });
    }
  };
}

function Row({ row }: { row: ExplainedRow }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const word = useSignalWord();
  const words = row.signals.map(word);
  if (row.saved) words.push(t('rr-sig-saved', { defaultValue: 'In your library' }));
  const link = paperTarget(row.work.id, row.work.locations.landingUrl) ?? { to: '/rmh-research/search', search: { q: row.work.title } };
  return (
    <PaperRow
      arrived
      title={row.work.title}
      link={link}
      authors={row.work.authors.map((x) => x.name)}
      moreAuthors={row.work.moreAuthors}
      line={[...words, t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(row.work.citedBy) })].join(' · ')}
    />
  );
}

/** Why OpenAlex was not asked, with when it resets: shared by "Papers like this one" and "Find later papers". */
export function useSpendReason() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const time = useTime();
  return (openalex: SourceStatus['openalex'], untilIso: string | null): string | null => {
    const until = untilIso ? time(untilIso) : '';
    return openalex === 'shut'
      ? t('rr-nb-shut', { defaultValue: "The site's OpenAlex allowance for today is low, so lists wait until {{time}}.", time: until })
      : openalex === 'lane-spent'
        ? t('rr-nb-lane-spent', { defaultValue: "Today's share of OpenAlex lists for these tools is spent. It resets at {{time}}.", time: until })
        : openalex === 'member-spent'
          ? t('rr-nb-member-spent', { defaultValue: "You have used today's {{n}} OpenAlex lists. They reset at {{time}}.", n: fig(COSCI_MEMBER_CREDITS_PER_DAY), time: until })
          : openalex === 'partial'
            ? t('rr-nb-partial', { defaultValue: 'OpenAlex stopped answering part way, so this list is short. Ask again later.' })
            : null;
  };
}

function StatusLine({ status, readAt }: { status: SourceStatus; readAt: string }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const day = useDay();
  const reason = useSpendReason()(status.openalex, status.until);
  return (
    <p className="pp-wk-note" dir="auto">
      {t('rr-nb-read', { defaultValue: 'OpenAlex, read {{day}}', day: day(readAt) })}
      {status.asked > 0 && status.resolved < status.asked
        ? ` · ${t('rr-nb-found', { defaultValue: '{{resolved}} of {{asked}} found.', resolved: fig(status.resolved), asked: fig(status.asked) })}`
        : null}
      {reason ? (
        <>
          {' '}
          <span>{reason}</span>
        </>
      ) : null}
    </p>
  );
}

function List({ data, strand }: { data: NeighboursResponse; strand: Strand }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  if (data.reason === 'too-few-citers') {
    return <p className="pp-wk-note" dir="auto">{t('rr-nb-cocited-few', { defaultValue: 'Too few papers cite this one to compare what they cite.' })}</p>;
  }
  const none =
    data.reason === 'none'
      ? strand === 'related'
        ? t('rr-nb-none', { defaultValue: 'OpenAlex lists no related papers for this one.' })
        : t('rr-nb-cocited-none', {
            defaultValue: 'No paper is cited alongside it by two or more of the {{among}} most cited papers that cite it.',
            among: fig(data.among ?? 0),
          })
      : null;
  return (
    <>
      {data.rows.length > 0 ? (
        <Rows label={strand === 'related' ? t('rr-nb-title', { defaultValue: 'Papers like this one' }) : t('rr-nb-cocited-title', { defaultValue: 'Cited together with it' })}>
          {data.rows.map((r) => (
            <Row key={r.work.id} row={r} />
          ))}
        </Rows>
      ) : null}
      {none ? <p className="pp-wk-note" dir="auto">{none}</p> : null}
      {strand === 'related' && !data.seed.refsKnown && data.rows.length > 0 ? (
        <p className="pp-wk-note" dir="auto">
          {t('rr-nb-no-refs', { defaultValue: 'OpenAlex holds no references for this paper, so the list rests on its text similarity alone.' })}
        </p>
      ) : null}
      <StatusLine status={data.status} readAt={data.readAt} />
    </>
  );
}

function StrandList({ id, strand, enabled }: { id: string; strand: Strand; enabled: boolean }) {
  const { t } = useTranslation(NS);
  const q = useQuery(neighboursQueryOptions(id, strand, enabled));
  if (!enabled) return null;
  if (q.isPending) return <Loading lines={3} />;
  if (q.isError) return <Failed onRetry={() => void q.refetch()}>{t('rr-source-error', { defaultValue: 'The index did not answer. It is usually back within a minute.' })}</Failed>;
  return <List data={q.data} strand={strand} />;
}

/** The Related part of a paper page. Hidden for a paper OpenAlex does not hold (no W id). */
export function NeighboursPanel({ workId }: { workId: string }) {
  const { t } = useTranslation(NS);
  const { data: session } = useSession();
  const member = !!session?.session;
  const signIn = useSignInHref();
  const { ref, near } = useNearView<HTMLDivElement>();
  const [cocited, setCocited] = useState(false);
  // The same query the list reads (one request): a paper OpenAlex does not hold hides the part.
  const related = useQuery(neighboursQueryOptions(workId, 'related', member && near));
  if (!/^W\d{2,12}$/.test(workId)) return null;
  if (related.data?.reason === 'not-in-graph') return null;
  return (
    <Part label={t('pp-wk-part-related', { defaultValue: 'Related' })} id="related">
      <div ref={ref}>
        {member ? (
          <>
            {near ? <StrandList id={workId} strand="related" enabled /> : <Loading lines={3} />}
            <div className="pp-wk-cocited">
              {cocited ? (
                <>
                  <h3 className="pp-wk-h3">{t('rr-nb-cocited-title', { defaultValue: 'Cited together with it' })}</h3>
                  <p className="pp-wk-note" dir="auto">
                    {t('rr-nb-cocited-method', {
                      defaultValue: 'Read from the reference lists of the {{among}} most cited papers that cite this one.',
                      among: COCITED_CITERS,
                    })}
                  </p>
                  <StrandList id={workId} strand="cocited" enabled />
                </>
              ) : (
                <Act onClick={() => setCocited(true)}>{t('rr-nb-cocited-open', { defaultValue: 'Find papers cited together' })}</Act>
              )}
            </div>
          </>
        ) : (
          <>
            <p>{t('pp-nb-signed-out', { defaultValue: 'Sign in to see related papers and what each shares with this one.' })}</p>
            <Act href={signIn}>{t('rr-sign-in', { defaultValue: 'Sign in' })}</Act>
          </>
        )}
      </div>
    </Part>
  );
}
