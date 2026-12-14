/**
 * How the member's saved papers connect (PR3, F7), the library's second view. On arrival it shows what is kept for
 * this set of papers (a peek, which asks OpenAlex nothing); anything else waits for "Find connections". Four lists,
 * each row a record (title, year, citations) with the reason it is there in the worked hand: which of the member's
 * papers point at it. A tag narrows the papers read, so a tag works as a reading list or a question.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ConnectionPair, ConnectionRow, ConnectionsResponse, ConnectionsResult } from '@/lib/rmh-research/cosci.contract';
import { findConnections } from '@/lib/rmh-research/cosci-actions';
import { connectionsPeekOptions } from '@/lib/rmh-research/cosci.queries';
import { ARRIVE_CLASS } from './arrive';
import { LibraryMapView } from './LibraryMap';
import { useFig } from './fig';
import { useSpendReason } from './NeighboursPanel';
import { Branch, Therefore, Tree } from './notation';
import { PaperA, SourceError } from './rows';

const NS = 'c-rmh-research';
type ListKind = 'foundations' | 'citing' | 'related';

function useWhen() {
  const { i18n } = useTranslation(NS);
  return (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZone: 'UTC', timeZoneName: 'short' }).format(
      new Date(iso),
    );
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
    <Branch className="rr-cn-row">
      <div className="rr-cn-row__main">
        <PaperA id={row.work.id} className="rr-cn-title rr-src">
          <bdi>{row.work.title}</bdi>
        </PaperA>
        <span className="rr-cn-meta">
          {row.work.year ? <span className="rr-num">{row.work.year}</span> : null}
          {row.work.year ? ' · ' : null}
          <span className="rr-num">{t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(row.work.citedBy) })}</span>
        </span>
        <span className="rr-cn-why rr-hand-worked" dir="auto">
          <Therefore silent /> {why}
        </span>
      </div>
    </Branch>
  );
}

function List({ kind, rows, title, note }: { kind: ListKind; rows: ConnectionRow[]; title: string; note?: string | null }) {
  const { t } = useTranslation(NS);
  const id = `rr-cn-${kind}`;
  return (
    <section className="rr-cn-list" aria-labelledby={id}>
      <h3 id={id} className="rr-cn-h">
        {title}
      </h3>
      {note ? (
        <p className="rr-cn-note" dir="auto">
          {note}
        </p>
      ) : rows.length === 0 ? (
        <p className="rr-cn-note" dir="auto">
          {t('rr-cn-none-yet', { defaultValue: 'None yet.' })}
        </p>
      ) : (
        <Tree className="rr-cn-tree" lead aria-labelledby={id}>
          {rows.map((r) => (
            <Row key={r.work.id} row={r} kind={kind} />
          ))}
        </Tree>
      )}
    </section>
  );
}

function Pairs({ pairs }: { pairs: ConnectionPair[] }) {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const pct = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0 });
  return (
    <section className="rr-cn-list" aria-labelledby="rr-cn-pairs">
      <h3 id="rr-cn-pairs" className="rr-cn-h">
        {t('rr-cn-pairs-h', { defaultValue: 'Your papers that share the most references' })}
      </h3>
      {pairs.length === 0 ? (
        <p className="rr-cn-note" dir="auto">
          {t('rr-cn-none-yet', { defaultValue: 'None yet.' })}
        </p>
      ) : (
        <Tree className="rr-cn-tree" lead aria-labelledby="rr-cn-pairs">
          {pairs.map((p) => (
            <Branch key={`${p.a.id}-${p.b.id}`} className="rr-cn-row">
              <div className="rr-cn-row__main">
                <span className="rr-cn-pair">
                  <PaperA id={p.a.id} className="rr-cn-title rr-src">
                    <bdi>{p.a.title || p.a.label}</bdi>
                  </PaperA>
                  <span className="rr-cn-and" aria-hidden="true">
                    {' & '}
                  </span>
                  <PaperA id={p.b.id} className="rr-cn-title rr-src">
                    <bdi>{p.b.title || p.b.label}</bdi>
                  </PaperA>
                </span>
                <span className="rr-cn-why rr-hand-worked" dir="auto">
                  <Therefore silent />{' '}
                  {t('rr-cn-why-pair', {
                    defaultValue: '{{a}} and {{b}} share {{n}} references, {{share}} of their combined lists',
                    a: p.a.label,
                    b: p.b.label,
                    n: fig(p.shared),
                    share: pct.format(p.jaccard),
                  })}
                </span>
              </div>
            </Branch>
          ))}
        </Tree>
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
      <p className="rr-cn-basis" dir="auto">
        {t('rr-cn-basis', { defaultValue: 'Read from {{read}} of your {{seeds}} papers that OpenAlex knows.', read: fig(r.basis.read), seeds: fig(r.basis.seeds) })}
        {r.basis.capped ? ` ${t('rr-cn-capped', { defaultValue: 'The 200 most recently touched were read.' })}` : null}
        {r.basis.outside > 0
          ? ` ${t('rr-cn-outside', { defaultValue: '{{n}} known only to PubMed cannot be connected.', n: fig(r.basis.outside) })}`
          : null}{' '}
        {t('rr-cn-found', { defaultValue: 'Found {{when}}. Kept for a day.', when: when(r.foundAt) })}
      </p>
      {statusReason ? (
        <p className="rr-cn-note" role="status" dir="auto">
          {statusReason}
        </p>
      ) : null}
    </>
  );
}

function Result({ r, fromPeek }: { r: ConnectionsResult; fromPeek: boolean }) {
  const { t } = useTranslation(NS);
  const reason = useSpendReason();
  const skipped = r.citingSkipped ? reason(r.citingSkipped, r.status.until) : null;
  return (
    <div className={`rr-cn-result ${fromPeek ? '' : ARRIVE_CLASS}`.trim()}>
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
  if (peek.isPending) body = <p className="rr-cn-note">{t('rr-loading', { defaultValue: 'Loading' })}</p>;
  else if (find.isPending) {
    body = (
      <p className="rr-cn-busy" role="status" aria-busy="true" dir="auto">
        {t('rr-cn-computing', { defaultValue: "Reading your papers' references" })}
      </p>
    );
  } else if (find.isError || peek.isError) body = <SourceError onRetry={() => find.mutate()} />;
  else if (result?.reason === 'need-two') {
    body = (
      <p className="rr-cn-note" dir="auto">
        {t('rr-cn-need-two', { defaultValue: 'Save at least two papers that OpenAlex knows to see how they connect.' })}
      </p>
    );
  } else if (result && view === 'map') {
    body = result.map ? (
      <div className={find.data ? ARRIVE_CLASS : undefined}>
        <Basis r={result} />
        <LibraryMapView map={result.map} />
      </div>
    ) : null;
  } else if (result) body = <Result r={result} fromPeek={!find.data} />;
  else body = null;

  const showButton = !find.isPending && result?.reason !== 'need-two';
  return (
    <section className="rr-cn" aria-labelledby="rr-cn-h">
      <h2 id="rr-cn-h" className="rr-cn-title-h">
        {view === 'map'
          ? tag
            ? t('rr-map-h-tag', { defaultValue: 'Your papers tagged {{tag}}, as a map', tag })
            : t('rr-map-h', { defaultValue: 'Your papers, as a map' })
          : tag
            ? t('rr-cn-h-tag', { defaultValue: 'How your papers tagged {{tag}} connect', tag })
            : t('rr-cn-h', { defaultValue: 'How your papers connect' })}
      </h2>
      <p className="rr-cn-method rr-hand-worked" dir="auto">
        <Therefore silent />{' '}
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
        <p className="rr-cn-acts">
          <button type="button" className="rr-btn" onClick={() => find.mutate()}>
            {result ? t('rr-cn-again', { defaultValue: 'Find connections again' }) : t('rr-cn-open', { defaultValue: 'Find connections' })}
          </button>
        </p>
      ) : null}
      {body}
    </section>
  );
}
