/**
 * /rmh-research/fields/$fieldId, one field: a concept page (kind F(ξ)) whose first condition is the field. Drop
 * leads back to the fields. Its number first, the works the field feed counts since the window opened, then what
 * it has cited most in that window as extension rows, its busiest topics as a measured tree (each a search inside
 * the field), and the register narrowed to it. The same page for every field.
 */
import { getRouteApi, Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { fieldFeedQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { useFieldNames } from './labels';
import { Branch, figureLocale, formatFigure, KindMark, Measure, Tee, Tree } from './notation';
import { LedgerSkeleton, SourceError, WorkRow } from './rows';
import { Composer } from './Composer';
import { useArrival } from './arrive';
import { nextUtcMidnight, useLocalTime } from './shared';

const route = getRouteApi('/rmh-research/fields/$fieldId');

export default function FieldPage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const { fieldId } = route.useParams();
  const names = useFieldNames();
  const local = useLocalTime();
  const field = fieldBySlug(fieldId);
  const feed = useQuery(fieldFeedQueryOptions(fieldId));
  const arrive = useArrival(!feed.isPending);
  if (!field) return null;
  const fig = (n: number) => formatFigure(n, i18n.language);
  const name = names.field(field.id);
  const max = Math.max(1, ...(feed.data?.results ?? []).map((w) => w.citedBy));
  const topics = feed.data?.topTopics ?? [];
  const topMax = Math.max(1, ...topics.map((x) => x.count));
  const since = feed.data
    ? new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(
        new Date(feed.data.since),
      )
    : '';

  return (
    <div className="fd">
      <header className="rr-wrap fd-top">
        <KindMark kind="concept" detail={t('rr-fd-kind', { defaultValue: 'a field · {{domain}}', domain: names.domain(field.domain) })} />
        <h1 className="rr-h1 fd-title">{name}</h1>
        <div className="fd-concept">
          <p className="fd-concept-head">
            <Tee />
            <span>{t('rr-fd-concept', { defaultValue: 'works' })}</span>
          </p>
          <Tree className="fd-conds" aria-label={t('rr-fd-conds', { defaultValue: 'Its conditions' })}>
            <Branch>
              <span className="fd-cond">
                <span className="fd-cond-lab">
                  <span className="fd-pre">{t('rr-fd-cond-in', { defaultValue: 'in' })}</span>{' '}
                  <b className="fd-term">{name}</b>
                </span>
                <Link
                  to="/rmh-research/fields"
                  className="fd-drop"
                  aria-label={t('rr-fd-drop-field', { defaultValue: 'Drop the condition in {{field}}', field: name })}
                >
                  {t('rr-rg-drop', { defaultValue: 'Drop' })}
                </Link>
              </span>
            </Branch>
            {feed.data ? (
              <Branch>
                <span className="fd-cond">
                  <span className="fd-cond-lab">
                    <span className="fd-pre">{t('rr-fd-cond-since', { defaultValue: 'published since' })}</span>{' '}
                    <span className="rr-num">{since}</span>
                  </span>
                </span>
              </Branch>
            ) : null}
          </Tree>
        </div>
        <div className="fd-find">
          <p className="rr-label">{t('rr-fd-find', { defaultValue: 'Search inside {{field}}', field: name })}</p>
          <Composer keep={{ field: field.id }} />
        </div>
      </header>

      <div className="rr-wrap fd-turn">
        <h2 className="rr-h2 fd-n">
          {feed.data && feed.data.mode !== 'top'
            ? t('rr-fd-n', { defaultValue: '{{n}} works since {{since}}', n: fig(feed.data.total), since })
            : t('rr-fd-n-pending', { defaultValue: 'Works that fall under it' })}
        </h2>
        {feed.data?.mode === 'top' ? (
          // The full feed could not be fetched today: these are the field's ten most cited, and the count is theirs.
          <p className="fd-src" suppressHydrationWarning>
            {t('rr-rs-works-top', {
              defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
              time: local(feed.data.until ?? nextUtcMidnight()),
            })}
          </p>
        ) : null}
        {feed.data ? <p className="fd-src">{t('rr-fd-src', { defaultValue: 'From OpenAlex.' })}</p> : null}
      </div>

      <div className="rr-wrap rr-split fd-body">
        <section aria-labelledby="fd-top" className="fd-main">
          <header className="fd-sec-head">
            <h3 id="fd-top" className="rr-h3 fd-h">
              {t('rr-fd-top', { defaultValue: 'Cited most' })}
            </h3>
            <p className="fd-sec-sub">{t('rr-fd-top-label', { defaultValue: 'The last twelve months' })}</p>
          </header>
          {feed.isPending ? (
            <LedgerSkeleton />
          ) : feed.isError ? (
            <SourceError onRetry={() => void feed.refetch()} />
          ) : (
            <ol className={`rr-ledger ${arrive}`}>
              {feed.data.results.map((w, i) => (
                <WorkRow key={w.id} work={w} n={i + 1} max={max} i={i} />
              ))}
            </ol>
          )}
        </section>
        <aside className="rr-sticky fd-rail" aria-label={t('rr-fd-rail', { defaultValue: 'About this field' })}>
          {topics.length ? (
            <section aria-labelledby="fd-topics" className="fd-topics">
              <h3 id="fd-topics" className="rr-h3 fd-h">
                {t('rr-fd-topics', { defaultValue: 'Busiest topics' })}
              </h3>
              <div className="fd-mtree">
                <Tree className="rr-draw" aria-labelledby="fd-topics">
                  {topics.map((tp, i) => (
                    <Branch key={tp.name} order={i}>
                      <Link to="/rmh-research/search" search={{ q: tp.name, field: field.id, sort: 'cited' }} className="fd-topic">
                        <bdi className="fd-topic-name" dir="auto">
                          {tp.name}
                        </bdi>
                        <span className="rr-num fd-topic-n">{fig(tp.count)}</span>
                        <Measure value={tp.count} base={topMax} label={tp.name} showValue={false} order={i} />
                      </Link>
                    </Branch>
                  ))}
                </Tree>
              </div>
            </section>
          ) : null}
          <section aria-labelledby="fd-people" className="fd-people">
            <h3 id="fd-people" className="rr-h3 fd-h">
              {t('rr-fd-people', { defaultValue: 'Researchers' })}
            </h3>
            <p className="fd-people-line">
              <span className="rr-formula" aria-hidden="true">
                r(ξ)
              </span>{' '}
              <Link to="/rmh-research/authors" search={{ field: field.id }} className="rr-link">
                {t('rr-fd-people-link', { defaultValue: 'The register in {{field}}', field: name })}
              </Link>
            </p>
          </section>
        </aside>
      </div>
    </div>
  );
}
