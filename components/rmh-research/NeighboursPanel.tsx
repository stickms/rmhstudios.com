/**
 * 7 Papers like this one (PR3 F5), for members. OpenAlex's related list, each row checked against this paper: the
 * references they share, a direct citation either way, the same topic or another field. On request, the papers most
 * often cited alongside it. Rows are the record's (stated hand); the signal words and the order are RMH's counting
 * (worked hand, ∴). Nothing is fetched until the panel comes near the screen, and never for a signed-out reader, who
 * sees a real example instead.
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
import { NEIGHBOURS_EXAMPLE } from '@/lib/rmh-research/examples';
import { useArrival } from './arrive';
import { useFig } from './fig';
import { Address, Branch, sectionId, Therefore, Tree } from './notation';
import { LedgerSkeleton, PaperA, SourceError } from './rows';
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
  return (
    <Branch className="rr-nb-row">
      <div className="rr-nb-row__main">
        <PaperA id={row.work.id} landing={row.work.locations.landingUrl} className="rr-nb-title rr-src">
          <bdi>{row.work.title}</bdi>
        </PaperA>
        <span className="rr-nb-meta">
          <span className="rr-nb-label">{row.label}</span>
          {' · '}
          <span className="rr-num">{t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(row.work.citedBy) })}</span>
        </span>
        <span className="rr-nb-signals rr-hand-worked" data-retracted={row.signals.some((s) => s.kind === 'retracted') ? 'true' : undefined} dir="auto">
          <Therefore silent /> {words.join(' · ')}
        </span>
      </div>
    </Branch>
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
    <p className="rr-nb-status" dir="auto">
      {t('rr-nb-read', { defaultValue: 'OpenAlex, read {{day}}', day: day(readAt) })}
      {status.asked > 0 && status.resolved < status.asked
        ? ` · ${t('rr-nb-found', { defaultValue: '{{resolved}} of {{asked}} found.', resolved: fig(status.resolved), asked: fig(status.asked) })}`
        : null}
      {reason ? (
        <>
          {' '}
          <span className="rr-nb-reason">{reason}</span>
        </>
      ) : null}
    </p>
  );
}

function List({ data, strand }: { data: NeighboursResponse; strand: Strand }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  if (data.reason === 'too-few-citers') {
    return <p className="rr-nb-note" dir="auto">{t('rr-nb-cocited-few', { defaultValue: 'Too few papers cite this one to compare what they cite.' })}</p>;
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
        <Tree className="rr-nb-tree" lead aria-label={strand === 'related' ? t('rr-nb-title', { defaultValue: 'Papers like this one' }) : t('rr-nb-cocited-title', { defaultValue: 'Cited together with it' })}>
          {data.rows.map((r) => (
            <Row key={r.work.id} row={r} />
          ))}
        </Tree>
      ) : null}
      {none ? <p className="rr-nb-note" dir="auto">{none}</p> : null}
      {strand === 'related' && !data.seed.refsKnown && data.rows.length > 0 ? (
        <p className="rr-nb-note rr-hand-worked" dir="auto">
          {t('rr-nb-no-refs', { defaultValue: 'OpenAlex holds no references for this paper, so the list rests on its text similarity alone.' })}
        </p>
      ) : null}
      {data.rows.length > 0 ? (
        <p className="rr-nb-order rr-hand-worked" dir="auto">
          {strand === 'related'
            ? t('rr-nb-order', { defaultValue: 'Order. References in common, then a direct citation, then the same field, then citations.' })
            : t('rr-nb-cocited-order', {
                defaultValue: 'Order. Papers citing both, then a direct citation, then the same field, then citations.',
              })}
        </p>
      ) : null}
      <StatusLine status={data.status} readAt={data.readAt} />
    </>
  );
}

function StrandList({ id, strand, enabled }: { id: string; strand: Strand; enabled: boolean }) {
  const q = useQuery(neighboursQueryOptions(id, strand, enabled));
  const arrive = useArrival(!q.isPending);
  if (!enabled) return null;
  if (q.isPending) return <LedgerSkeleton rows={3} />;
  if (q.isError) return <SourceError onRetry={() => void q.refetch()} />;
  return (
    <div className={arrive || undefined}>
      <List data={q.data} strand={strand} />
    </div>
  );
}

function Example() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const day = useDay();
  const signIn = useSignInHref();
  const ex = NEIGHBOURS_EXAMPLE;
  return (
    <>
      <p className="rr-nb-note" dir="auto">
        {t('rr-nb-signed-out', {
          defaultValue: 'Sign in to see the papers OpenAlex lists as related to this one, each with the references it shares with it.',
        })}{' '}
        <a className="rr-link" href={signIn}>
          {t('rr-sign-in', { defaultValue: 'Sign in' })}
        </a>
      </p>
      <p className="rr-nb-example" dir="auto">
        {t('rr-nb-example', { defaultValue: 'Example. Papers like {{label}}, read {{day}}', label: ex.seed.label, day: day(`${ex.readOn}T00:00:00Z`) })}
      </p>
      <Tree className="rr-nb-tree" lead aria-label={t('rr-nb-example-list', { defaultValue: 'Example list' })}>
        {ex.rows.map((r) => (
          <Branch key={r.id} className="rr-nb-row">
            <div className="rr-nb-row__main">
              <PaperA id={r.id} className="rr-nb-title rr-src">
                <bdi>{r.title}</bdi>
              </PaperA>
              <span className="rr-nb-meta">
                <span className="rr-num">{r.year}</span>
                {' · '}
                <span className="rr-num">{t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(r.citedBy) })}</span>
              </span>
              <span className="rr-nb-signals rr-hand-worked" dir="auto">
                <Therefore silent />{' '}
                {[
                  t('rr-sig-related', { defaultValue: 'OpenAlex lists it as related' }),
                  t('rr-sig-shared-refs', { defaultValue: 'References in common {{n}} of {{of}}', n: fig(r.sharedRefs), of: fig(ex.seed.refs) }),
                  ...(r.citesSeed ? [t('rr-sig-cites-seed', { defaultValue: 'Cites this paper' })] : []),
                ].join(' · ')}
              </span>
            </div>
          </Branch>
        ))}
      </Tree>
      <p className="rr-nb-status" dir="auto">
        {t('rr-nb-found', { defaultValue: '{{resolved}} of {{asked}} found.', resolved: fig(ex.found.resolved), asked: fig(ex.found.asked) })}
      </p>
    </>
  );
}

/** Section 7 of a paper page. Hidden for a paper OpenAlex does not hold (no W id). */
export function NeighboursPanel({ workId }: { workId: string }) {
  const { t } = useTranslation(NS);
  const { data: session } = useSession();
  const member = !!session?.session;
  const { ref, near } = useNearView<HTMLElement>();
  const [cocited, setCocited] = useState(false);
  // The same query the list reads (one request): a paper OpenAlex does not hold hides the section.
  const related = useQuery(neighboursQueryOptions(workId, 'related', member && near));
  if (!/^W\d{2,12}$/.test(workId)) return null;
  if (related.data?.reason === 'not-in-graph') return null;
  const title = t('rr-nb-title', { defaultValue: 'Papers like this one' });
  return (
    <section ref={ref} id={sectionId('7')} className="wk-falls rr-nb" aria-labelledby="rr-nb-h">
      <div className="rr-nb__head">
        <div className="rr-addressed">
          <Address n="7" title={title} />
          <h2 id="rr-nb-h" className="wk-h">
            {title}
          </h2>
        </div>
        <p className="rr-nb-method rr-hand-worked" dir="auto">
          {t('rr-nb-method', {
            defaultValue: 'OpenAlex lists these as related by comparing titles, abstracts and venues. RMH then counts the references each shares with this paper.',
          })}
        </p>
      </div>
      <div className="wk-falls__body rr-nb__body">
        {member ? (
          <>
            <StrandList id={workId} strand="related" enabled={near} />
            <div className="rr-nb-cocited">
              <h3 className="rr-nb-h3">{t('rr-nb-cocited-title', { defaultValue: 'Cited together with it' })}</h3>
              <p className="rr-nb-method rr-hand-worked" dir="auto">
                {t('rr-nb-cocited-method', {
                  defaultValue: 'Read from the reference lists of the {{among}} most cited papers that cite this one.',
                  among: COCITED_CITERS,
                })}
              </p>
              {cocited ? (
                <StrandList id={workId} strand="cocited" enabled />
              ) : (
                <button type="button" className="rr-btn rr-btn--sm" onClick={() => setCocited(true)}>
                  {t('rr-nb-cocited-open', { defaultValue: 'Find papers cited together' })}
                </button>
              )}
            </div>
          </>
        ) : (
          <Example />
        )}
      </div>
    </section>
  );
}
