/**
 * How the member's saved papers connect, the library's second view. On arrival it shows what is kept for this set of
 * papers (a peek, which asks OpenAlex nothing); anything else waits for "Find connections". Four lists, each row a
 * paper (title, year, citations) with the reason it is there: which of the member's papers point at it. A tag narrows
 * the papers read, so a tag works as a reading list or a question. The same data is the map (LibraryMap.tsx), whose
 * rows carry the same words, so each view is the other's list twin.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { COSCI_MEMBER_CREDITS_PER_DAY, type ConnectionPair, type ConnectionRow, type ConnectionsResponse, type ConnectionsResult, type SourceStatus } from '@/lib/rmh-research/cosci.contract';
import { findConnections } from '@/lib/rmh-research/cosci-actions';
import { connectionsPeekOptions } from '@/lib/rmh-research/cosci.queries';
import { useFig } from './fig';
import { LibraryMapView } from './LibraryMap';
import { PaperName } from './LibraryNotices';
import { Act } from './paper/controls';
import { Failed, Loading, Rows } from './paper/lists';

const NS = 'c-rmh-research';
type ListKind = 'foundations' | 'citing' | 'related';

function useWhen() {
  const { i18n } = useTranslation(NS);
  return (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZone: 'UTC', timeZoneName: 'short' }).format(
      new Date(iso),
    );
}

/** Why OpenAlex was not asked, with when it resets. */
function useSpendReason() {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const time = (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZone: 'UTC', timeZoneName: 'short' }).format(new Date(iso));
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

function Row({ row, kind }: { row: ConnectionRow; kind: ListKind }) {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const names = new Intl.ListFormat(i18n.language, { type: 'conjunction' }).format(row.seeds);
  const more = row.n > row.seeds.length;
  // With more papers than are named, the names are some of them ("among them"), never a closed list.
  const why = more
    ? kind === 'foundations'
      ? t('rr-cn-why-foundation-some', { defaultValue: 'Cited by {{n}} of your papers, among them {{names}}', n: fig(row.n), names })
      : kind === 'citing'
        ? t('rr-cn-why-citing-some', { defaultValue: 'Cites {{n}} of your papers, among them {{names}}', n: fig(row.n), names })
        : t('rr-cn-why-related-some', {
            defaultValue: 'OpenAlex lists it as related to {{n}} of your papers, among them {{names}}',
            n: fig(row.n),
            names,
          })
    : kind === 'foundations'
      ? t('rr-cn-why-foundation', { defaultValue: 'Cited by {{n}} of your papers: {{names}}', n: fig(row.n), names })
      : kind === 'citing'
        ? t('rr-cn-why-citing', { defaultValue: 'Cites {{n}} of your papers: {{names}}', n: fig(row.n), names })
        : t('rr-cn-why-related', { defaultValue: 'OpenAlex lists it as related to {{n}} of your papers: {{names}}', n: fig(row.n), names });
  return (
    <li>
      <div className="pp-paper-row">
        <p className="pp-paper-title">
          <PaperName id={row.work.id}>
            <bdi dir="auto">{row.work.title}</bdi>
          </PaperName>
        </p>
        <p className="pp-row-typed">
          {row.work.year ? `${row.work.year} · ` : ''}
          {t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(row.work.citedBy) })}
        </p>
        <p className="pp-paper-authors" dir="auto">
          {why}
        </p>
      </div>
    </li>
  );
}

function List({ kind, rows, title, note }: { kind: ListKind; rows: ConnectionRow[]; title: string; note?: string | null }) {
  const { t } = useTranslation(NS);
  const id = `lb-cn-${kind}`;
  return (
    <section className="pp-lib-list" aria-labelledby={id}>
      <h3 id={id} className="pp-lib-h3">
        {title}
      </h3>
      {note ? (
        <p className="pp-lib-note" dir="auto">
          {note}
        </p>
      ) : rows.length === 0 ? (
        <p className="pp-lib-note" dir="auto">
          {t('rr-cn-none-yet', { defaultValue: 'None yet.' })}
        </p>
      ) : (
        <Rows label={title}>
          {rows.map((r) => (
            <Row key={r.work.id} row={r} kind={kind} />
          ))}
        </Rows>
      )}
    </section>
  );
}

function Pairs({ pairs }: { pairs: ConnectionPair[] }) {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const pct = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0 });
  const title = t('rr-cn-pairs-h', { defaultValue: 'Your papers that share the most references' });
  return (
    <section className="pp-lib-list" aria-labelledby="lb-cn-pairs">
      <h3 id="lb-cn-pairs" className="pp-lib-h3">
        {title}
      </h3>
      {pairs.length === 0 ? (
        <p className="pp-lib-note" dir="auto">
          {t('rr-cn-none-yet', { defaultValue: 'None yet.' })}
        </p>
      ) : (
        <Rows label={title}>
          {pairs.map((p) => (
            <li key={`${p.a.id}-${p.b.id}`}>
              <div className="pp-paper-row">
                <p className="pp-paper-title">
                  <PaperName id={p.a.id}>
                    <bdi dir="auto">{p.a.title || p.a.label}</bdi>
                  </PaperName>
                </p>
                <p className="pp-paper-title">
                  <PaperName id={p.b.id}>
                    <bdi dir="auto">{p.b.title || p.b.label}</bdi>
                  </PaperName>
                </p>
                <p className="pp-paper-authors" dir="auto">
                  {t('rr-cn-why-pair', {
                    defaultValue: '{{a}} and {{b}} share {{n}} references, {{share}} of their combined lists',
                    a: p.a.label,
                    b: p.b.label,
                    n: fig(p.shared),
                    share: pct.format(p.jaccard),
                  })}
                </p>
              </div>
            </li>
          ))}
        </Rows>
      )}
    </section>
  );
}

/** What was read and when, and why anything was not: the same over the lists and the map. */
function Basis({ r }: { r: ConnectionsResult }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const when = useWhen();
  const reason = useSpendReason();
  const statusReason = r.status.openalex !== 'ok' ? reason(r.status.openalex, r.status.until) : null;
  return (
    <>
      <p className="pp-lib-note" dir="auto">
        {t('rr-cn-basis', { defaultValue: 'Read from {{read}} of your {{seeds}} papers that OpenAlex knows.', read: fig(r.basis.read), seeds: fig(r.basis.seeds) })}
        {r.basis.capped ? ` ${t('rr-cn-capped', { defaultValue: 'The 200 most recently touched were read.' })}` : null}
        {r.basis.outside > 0
          ? ` ${t('rr-cn-outside', { defaultValue: '{{n}} known only to PubMed cannot be connected.', n: fig(r.basis.outside) })}`
          : null}{' '}
        {t('rr-cn-found', { defaultValue: 'Found {{when}}. Kept for a day.', when: when(r.foundAt) })}
      </p>
      {statusReason ? (
        <p className="pp-lib-note" role="status" dir="auto">
          {statusReason}
        </p>
      ) : null}
    </>
  );
}

function Result({ r }: { r: ConnectionsResult }) {
  const { t } = useTranslation(NS);
  const reason = useSpendReason();
  const skipped = r.citingSkipped ? reason(r.citingSkipped, r.status.until) : null;
  return (
    <div className="pp-lib-result">
      <Basis r={r} />
      <List kind="foundations" rows={r.foundations} title={t('rr-cn-foundations-h', { defaultValue: 'Works several of your papers cite' })} />
      <List
        kind="citing"
        rows={r.citing}
        title={t('rr-cn-citing-h', { defaultValue: 'Papers citing several of yours' })}
        note={skipped ? t('rr-cn-citing-skipped', { defaultValue: 'Not read this time. {{reason}}', reason: skipped }) : null}
      />
      <List kind="related" rows={r.related} title={t('rr-cn-related-h', { defaultValue: 'Works OpenAlex lists as related to several of yours' })} />
      <Pairs pairs={r.pairs} />
    </div>
  );
}

export function LibraryConnections({ tag, view }: { tag: string | undefined; view: 'lists' | 'map' }) {
  const { t } = useTranslation(NS);
  const qc = useQueryClient();
  const opts = connectionsPeekOptions(tag, true);
  const peek = useQuery(opts);
  const find = useMutation({
    mutationFn: () => findConnections(tag),
    onSuccess: (res) => qc.setQueryData<ConnectionsResponse>(opts.queryKey, res),
  });
  const result = find.data?.result ?? peek.data?.result ?? null;

  let body;
  if (peek.isPending) body = <Loading lines={3} />;
  else if (find.isPending) body = <Loading lines={3} label={t('rr-cn-computing', { defaultValue: "Reading your papers' references" })} />;
  else if (find.isError || peek.isError) {
    body = <Failed onRetry={() => find.mutate()}>{t('rr-sx-error', { defaultValue: 'The index did not answer. Nothing is cached for this question.' })}</Failed>;
  } else if (result?.reason === 'need-two') {
    body = (
      <p className="pp-lib-note" dir="auto">
        {t('rr-cn-need-two', { defaultValue: 'Save at least two papers that OpenAlex knows to see how they connect.' })}
      </p>
    );
  } else if (result && view === 'map') {
    body = result.map ? (
      <div>
        <Basis r={result} />
        <LibraryMapView map={result.map} />
      </div>
    ) : null;
  } else if (result) body = <Result r={result} />;
  else body = null;

  const showButton = !find.isPending && !peek.isPending && result?.reason !== 'need-two';
  return (
    <section className="pp-lib-conn" aria-labelledby="lb-cn-h">
      <h3 id="lb-cn-h" className="pp-lib-h3">
        {view === 'map'
          ? tag
            ? t('rr-map-h-tag', { defaultValue: 'Your papers tagged {{tag}}, as a map', tag })
            : t('rr-map-h', { defaultValue: 'Your papers, as a map' })
          : tag
            ? t('rr-cn-h-tag', { defaultValue: 'How your papers tagged {{tag}} connect', tag })
            : t('rr-cn-h', { defaultValue: 'How your papers connect' })}
      </h3>
      <p className="pp-lib-note" dir="auto">
        {view === 'map'
          ? t('rr-map-method', {
              defaultValue:
                'Your most recently touched papers and the works the lists name most, grouped by OpenAlex subfield. A line joins two when one cites the other, when they share three or more references, or when OpenAlex lists one as related to yours.',
            })
          : t('rr-cn-method', {
              defaultValue:
                "Counted from OpenAlex: the references of your papers, the papers that cite them, and OpenAlex's related lists. A work is listed when at least two of your papers point at it. Nothing you have saved is listed.",
            })}
      </p>
      {showButton ? (
        <div>
          <Act onClick={() => find.mutate()}>
            {result ? t('rr-cn-again', { defaultValue: 'Find connections again' }) : t('rr-cn-open', { defaultValue: 'Find connections' })}
          </Act>
        </div>
      ) : null}
      {body}
    </section>
  );
}
