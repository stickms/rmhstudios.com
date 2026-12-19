/**
 * /rmh-research/fields: the 26 fields of science in four domains, as a place on the silo wall. The data is the site's own
 * table of fields and, when it has answered, the pulse's count of articles by field. `fieldsPlace` (fields-place.ts)
 * makes the `Place` from them and `PlaceSheet` draws it as the document and publishes it to the room.
 *
 * What only the document has (the room never shows it, and PlaceSheet does not render it while the room runs): the
 * note that the counts are missing when the pulse failed, and the census with its table.
 */
import { useId, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { useFig } from '../fig';
import { useFieldNames } from '../labels';
import { Act } from '../paper/controls';
import { figureLocale } from '../paper/figures';
import { Failed, Table } from '../paper/lists';
import PlaceSheet from '../paper/PlaceSheet';
import { Part } from '../paper/Sheet';
import { useSession } from '@/components/Providers';
import { fieldsPlace } from './fields-place';

export default function FieldsPlace() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = useFig();
  const names = useFieldNames();
  const pulse = useQuery(pulseQueryOptions());
  const { data: session } = useSession();
  const [asTable, setAsTable] = useState(false);
  const tableId = useId();
  const counts = pulse.data ? new Map(pulse.data.fields.map((f) => [f.id, f.count])) : null;
  // A date or a name in the reader's script, set inside a line written in another, keeps its own order (the Unicode isolates).
  const isolate = (v: string) => `\u2068${v}\u2069`;
  const since = pulse.data
    ? new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(pulse.data.since))
    : '';
  const place = fieldsPlace(counts, {
    title: t('pp-fields-title', { defaultValue: 'Fields' }),
    line:
      pulse.data && pulse.data.total > 0
        ? t('pp-fields-typed', { defaultValue: '{{n}} articles since {{date}} in 26 fields', n: fig(pulse.data.total), date: isolate(since) })
        : t('pp-fields-typed-none', { defaultValue: '26 fields in four domains' }),
    lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
    researchers: t('pp-nav-register', { defaultValue: 'Researchers' }),
    kind: t('pp-field-kind', { defaultValue: 'Field' }),
    topic: t('rr-tp-topic', { defaultValue: 'Topic' }),
    topics: session ? t('rr-wk-topics', { defaultValue: 'Topics' }) : null,
    domain: (id) => names.domain(id),
    field: (id) => names.field(id),
    articles: (count) => t('rr-silo-articles', { defaultValue_one: '{{n}} article', defaultValue: '{{n}} articles', count, n: fig(count) }),
  });
  const tableRows = DOMAINS.flatMap((d) =>
    fieldsInDomain(d.id).map((f) => ({
      field: names.field(f.id),
      domain: names.domain(d.id),
      count: counts ? fig(counts.get(f.id) ?? 0) : '',
    })),
  );

  return (
    <PlaceSheet
      place={place}
      listLabel={t('pp-fields-title', { defaultValue: 'Fields' })}
      extra={
        <>
          {pulse.isError ? (
            <Part label={t('pp-fields-failed-label', { defaultValue: 'Counts' })}>
              <Failed onRetry={() => void pulse.refetch()}>{t('pp-fields-failed', { defaultValue: 'OpenAlex did not answer, so the counts are missing.' })}</Failed>
            </Part>
          ) : null}
          {counts ? (
            <Part label={t('pp-fields-census', { defaultValue: 'Census' })} wide>
              <p className="pp-fl-caption">{t('pp-fields-caption', { defaultValue: 'OpenAlex, articles by main field.' })}</p>
              <div>
                <Act onClick={() => setAsTable((o) => !o)} aria-expanded={asTable} aria-controls={tableId}>
                  {asTable ? t('pp-as-figure', { defaultValue: 'As a figure' }) : t('pp-as-table', { defaultValue: 'As a table' })}
                </Act>
              </div>
              <div id={tableId} className={asTable ? undefined : 'pp-vh'}>
                <Table
                  caption={t('pp-fields-table', { defaultValue: 'Articles by main field' })}
                  columns={[
                    { key: 'field', label: t('pp-fields-col-field', { defaultValue: 'Field' }) },
                    { key: 'domain', label: t('pp-fields-col-domain', { defaultValue: 'Domain' }) },
                    { key: 'count', label: t('pp-fields-col-count', { defaultValue: 'Articles' }), numeric: true },
                  ]}
                  rows={tableRows}
                  rowHeader
                />
              </div>
            </Part>
          ) : null}
        </>
      }
    />
  );
}
