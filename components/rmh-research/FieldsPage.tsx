/**
 * /rmh-research/fields, a concept page (kind F(ξ)): the 26 fields of science in four domains. Its number first, the
 * articles published in the pulse window, then the census, each field a measured stroke on one linear scale. The
 * window is fixed by the pulse call, so it is stated, not offered as an argument. Field-agnostic on purpose: every
 * field has the same page and the same tools.
 */
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { Census } from './Census';
import { figureLocale, formatFigure, KindMark } from './notation';
import { SourceError } from './rows';
import { Plate } from './Plate';

export default function FieldsPage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const pulse = useQuery(pulseQueryOptions());
  const fig = (n: number) => formatFigure(n, i18n.language);
  const counts = pulse.data ? new Map(pulse.data.fields.map((f) => [f.id, f.count])) : null;
  const since = pulse.data
    ? new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(
        new Date(pulse.data.since),
      )
    : '';

  return (
    <div className="fl">
      <header className="rr-wrap fl-top">
        <KindMark kind="concept" detail={t('rr-fl-kind', { defaultValue: 'the fields of science' })} />
        <h1 className="rr-h1 fl-title">
          {pulse.data
            ? t('rr-fl-h1-n', { defaultValue: '{{n}} articles in 26 fields', n: fig(pulse.data.total) })
            : t('rr-fl-h1', { defaultValue: '26 fields in four domains' })}
        </h1>
        <p className="rr-lede fl-lede">
          {pulse.data
            ? t('rr-fl-lede-since', {
                defaultValue: 'Published since {{since}}. Each counts once, under its main field.',
                since,
              })
            : t('rr-fl-lede-2', { defaultValue: 'OpenAlex files every paper under one of 26 fields in four domains.' })}
        </p>
        {pulse.data ? (
          <p className="fl-src">
            {t('rr-fl-src', {
              defaultValue: 'OpenAlex, articles grouped by primary field. Lengths share one linear scale.',
            })}
          </p>
        ) : null}
        <Plate placement="fields" className="fl-plate" />
      </header>
      <section className="rr-wrap fl-body" aria-label={t('rr-fl-census', { defaultValue: 'The census' })}>
        {pulse.isError ? <SourceError onRetry={() => void pulse.refetch()} /> : null}
        <Census counts={counts} headingLevel="h2" />
      </section>
    </div>
  );
}
