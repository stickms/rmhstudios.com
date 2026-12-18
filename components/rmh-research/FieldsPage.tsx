/**
 * /rmh-research/fields: the 26 fields of science in four domains, on paper. The placard carries the number (articles
 * published since the pulse window opened); each domain is a part holding its fields as rows, each a link with its
 * count in the typed hand and a thin ink bar on one linear scale across all 26. "As a table" shows the same census as
 * a table. The window is fixed by the pulse call, so it is stated, not offered as an argument. Every field has the
 * same page and the same tools.
 */
import { useId, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { Act } from './paper/controls';
import { figureLocale } from './paper/figures';
import { Failed, Row, Rows, Table } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig } from './fig';
import { useFieldNames } from './labels';

export default function FieldsPage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = useFig();
  const names = useFieldNames();
  const pulse = useQuery(pulseQueryOptions());
  const [asTable, setAsTable] = useState(false);
  const tableId = useId();
  const counts = pulse.data ? new Map(pulse.data.fields.map((f) => [f.id, f.count])) : null;
  const top = Math.max(1, ...(counts ? [...counts.values()] : [1]));
  const since = pulse.data
    ? new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(
        new Date(pulse.data.since),
      )
    : '';
  const tableRows = DOMAINS.flatMap((d) =>
    fieldsInDomain(d.id).map((f) => ({
      field: names.field(f.id),
      domain: names.domain(d.id),
      count: counts ? fig(counts.get(f.id) ?? 0) : '',
    })),
  );

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-fields-kind', { defaultValue: 'Fields' })}
        title={t('pp-fields-title', { defaultValue: 'Fields' })}
        typed={
          pulse.data && pulse.data.total > 0
            ? t('pp-fields-typed', { defaultValue: '{{n}} articles since {{date}} in 26 fields', n: fig(pulse.data.total), date: since })
            : t('pp-fields-typed-none', { defaultValue: '26 fields in four domains' })
        }
      />
      {pulse.isError ? (
        <Part label={t('pp-fields-failed-label', { defaultValue: 'Counts' })}>
          <Failed onRetry={() => void pulse.refetch()}>{t('pp-fields-failed', { defaultValue: 'OpenAlex did not answer, so the counts are missing.' })}</Failed>
        </Part>
      ) : null}
      {DOMAINS.map((d) => (
        <Part key={d.id} id={`domain-${d.slug}`} label={names.domain(d.id)}>
          <Rows label={names.domain(d.id)}>
            {fieldsInDomain(d.id).map((f) => {
              const n = counts?.get(f.id);
              return (
                <Row key={f.id}>
                  <div className="pp-fl-line">
                    <Act to="/rmh-research/fields/$fieldId" params={{ fieldId: f.slug }}>
                      <bdi dir="auto">{names.field(f.id)}</bdi>
                    </Act>
                    {n != null ? (
                      <>
                        <span className="pp-fl-n pp-data">{fig(n)}</span>
                        <span className="pp-fl-track" aria-hidden="true">
                          <span className="pp-fl-bar" style={{ ['--v' as string]: n / top }} />
                        </span>
                      </>
                    ) : null}
                  </div>
                </Row>
              );
            })}
          </Rows>
        </Part>
      ))}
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
    </SheetBody>
  );
}
