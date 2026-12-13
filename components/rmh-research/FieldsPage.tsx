/**
 * /rmh-research/fields: the four domains as folders, then every field as a row with its count of the last three
 * months and a bar for that count. Field-agnostic on purpose: every field has the same page and the same tools.
 */
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { Trail } from './chrome';
import { Folders } from './Folders';
import { domainKey, useFieldNames } from './labels';
import { useCompact } from './shared';

export default function FieldsPage() {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const compact = useCompact();
  const pulse = useQuery(pulseQueryOptions());
  const counts = new Map((pulse.data?.fields ?? []).map((f) => [f.id, f.count]));
  const max = Math.max(1, ...counts.values());
  return (
    <div className="rr-wrap">
      <header className="rr-pagehead">
        <Trail steps={[{ label: t('rr-nav-fields', { defaultValue: 'Fields' }) }]} />
        <h1 className="rr-h1">
          {t('rr-fl-title', { defaultValue: 'Every field of science,' })} <span className="rr-tone">{t('rr-fl-title-2', { defaultValue: 'on one bench' })}</span>
        </h1>
        <p className="rr-lede">
          {t('rr-fl-lede', {
            defaultValue: 'OpenAlex files every paper under one of 26 fields in four domains. Each field has the same tools here.',
          })}
        </p>
      </header>
      <Folders counts={counts} />
      <section className="rr-section" aria-labelledby="fl-all">
        <h2 id="fl-all" className="rr-h2 fl-all-title">
          {t('rr-fl-all', { defaultValue: 'All 26, by domain' })}
        </h2>
        <div className="fl-domains">
          {DOMAINS.map((d) => (
            <section key={d.id} className="fl-domain" data-domain={domainKey(d.id)} aria-labelledby={`fl-d-${d.id}`}>
              <h3 id={`fl-d-${d.id}`} className="fl-domain-name">
                {names.domain(d.id)}
              </h3>
              <ul className="fl-list">
                {fieldsInDomain(d.id).map((f) => (
                  <li key={f.id}>
                    <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: f.slug }} className="fl-row">
                      <span className="fl-code">{f.code}</span>
                      <span className="fl-name">{names.field(f.id)}</span>
                      <span className="fl-count rr-num">{counts.get(f.id) ? compact(counts.get(f.id) ?? 0) : ''}</span>
                      <span className="fl-bar" aria-hidden="true">
                        <span style={{ ['--v' as string]: (counts.get(f.id) ?? 0) / max }} />
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
        {pulse.data ? (
          <p className="rr-meta fl-note">
            {t('rr-fl-note', { defaultValue: 'Counts are articles published in the last three months, from OpenAlex.' })}
          </p>
        ) : null}
      </section>
    </div>
  );
}
