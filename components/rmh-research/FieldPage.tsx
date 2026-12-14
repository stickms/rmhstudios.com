/**
 * /rmh-research/fields/$fieldId: one field. A search scoped to it, what it has cited most in the last twelve months,
 * its busiest topics in that window, and its part of the register. The same page for every field.
 */
import { getRouteApi, Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { fieldFeedQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { Trail } from './chrome';
import { ArrowIcon } from './icons';
import { domainKey, useFieldNames } from './labels';
import { LedgerSkeleton, SourceError, WorkRow } from './rows';
import { useArrival } from './arrive';
import { SearchBox } from './SearchBox';
import { nextUtcMidnight, useCompact, useLocalTime, useNumber } from './shared';

const route = getRouteApi('/rmh-research/fields/$fieldId');

export default function FieldPage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const { fieldId } = route.useParams();
  const names = useFieldNames();
  const num = useNumber();
  const compact = useCompact();
  const local = useLocalTime();
  const field = fieldBySlug(fieldId);
  const feed = useQuery(fieldFeedQueryOptions(fieldId));
  const arrive = useArrival(!feed.isPending);
  if (!field) return null;
  const name = names.field(field.id);
  const max = Math.max(1, ...(feed.data?.results ?? []).map((w) => w.citedBy));
  const topMax = Math.max(1, ...(feed.data?.topTopics ?? []).map((x) => x.count));
  const since = feed.data
    ? new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(feed.data.since))
    : '';

  return (
    <div className="fd" data-domain={domainKey(field.domain)}>
      <header className="fd-band">
        <div className="rr-wrap rr-pagehead">
          <Trail steps={[{ label: t('rr-nav-fields', { defaultValue: 'Fields' }), to: '/rmh-research/fields' }, { label: name }]} />
          <p className="rr-label fd-code">
            {field.code} · {names.domain(field.domain)}
          </p>
          <h1 className="rr-display fd-title">{name}</h1>
          {feed.data?.mode === 'top' ? (
            // The full feed could not be fetched today: these are the field's ten most cited, and the count is theirs.
            <p className="rr-lede" suppressHydrationWarning>
              {t('rr-rs-works-top', {
                defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                time: local(feed.data.until ?? nextUtcMidnight()),
              })}
            </p>
          ) : feed.data ? (
            <p className="rr-lede">
              {t('rr-fd-lede', {
                defaultValue: '{{n}} papers published since {{since}}. Search inside the field, or start from what it cites most.',
                n: num(feed.data.total),
                since,
              })}
            </p>
          ) : null}
          <SearchBox keep={{ field: field.id }} />
        </div>
      </header>

      <div className="rr-wrap rr-split fd-body">
        <section aria-labelledby="fd-top">
          <header className="rr-sechead">
            <p className="rr-label">{t('rr-fd-top-label', { defaultValue: 'The last twelve months' })}</p>
            <h2 id="fd-top" className="rr-h2">
              {t('rr-fd-top', { defaultValue: 'Cited most' })}
            </h2>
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
        <aside className="rr-sticky fd-rail">
          {feed.data?.topTopics.length ? (
            <section className="rr-panel" aria-labelledby="fd-topics">
              <h2 id="fd-topics" className="rr-label">
                {t('rr-fd-topics', { defaultValue: 'Busiest topics' })}
              </h2>
              <ol className="fd-topics">
                {feed.data.topTopics.map((tp) => (
                  <li key={tp.name}>
                    <Link to="/rmh-research/search" search={{ q: tp.name, field: field.id, sort: 'cited' }} className="fd-topic">
                      <span className="rr-src">{tp.name}</span>
                      <span className="rr-num">{compact(tp.count)}</span>
                      <span className="rr-meter-track" aria-hidden="true">
                        <span className="rr-meter-fill" style={{ ['--v' as string]: tp.count / topMax }} />
                      </span>
                    </Link>
                  </li>
                ))}
              </ol>
            </section>
          ) : null}
          <section className="rr-panel" aria-labelledby="fd-people">
            <h2 id="fd-people" className="rr-label">
              {t('rr-fd-people', { defaultValue: 'Researchers' })}
            </h2>
            <p className="fd-people-line">{t('rr-fd-people-line', { defaultValue: 'The register, narrowed to this field.' })}</p>
            <Link to="/rmh-research/authors" search={{ field: field.id }} className="rr-btn">
              {t('rr-fd-people-cta', { defaultValue: 'Open the register' })}
              <ArrowIcon />
            </Link>
          </section>
        </aside>
      </div>
    </div>
  );
}
