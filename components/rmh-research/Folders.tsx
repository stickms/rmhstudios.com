/**
 * The four domains as stacked file folders: each domain a band in its colour, its fields as tabs on the band's top
 * edge. Pressing a tab opens its band onto the field (its count this quarter and a link to its page). Tabs lift on hover; the band opens over 0.65s, instantly under Still. The idea is from Mosby's Files
 * (REFERENCES.md).
 */
import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { DOMAINS, fieldsInDomain, type Field } from '@/lib/rmh-research/scholar/fields';
import { ArrowIcon } from './icons';
import { domainKey, useFieldNames } from './labels';
import { useCompact, useNumber } from './shared';

export function Folders({ counts, initial }: { counts?: ReadonlyMap<number, number>; initial?: number }) {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const num = useNumber();
  const compact = useCompact();
  const [open, setOpen] = useState<number | null>(initial ?? null);
  const chosen: Field | undefined = DOMAINS.flatMap((d) => fieldsInDomain(d.id)).find((f) => f.id === open);

  return (
    <div className="rr-folders">
      {DOMAINS.map((d, di) => {
        const fields = fieldsInDomain(d.id);
        const isOpen = chosen?.domain === d.id;
        const total = fields.reduce((n, f) => n + (counts?.get(f.id) ?? 0), 0);
        return (
          <section
            key={d.id}
            className="rr-folder"
            data-domain={domainKey(d.id)}
            data-open={isOpen || undefined}
            style={{ zIndex: di + 1, ['--dom' as string]: `var(--rr-d-${d.slug})` }}
            aria-labelledby={`rr-folder-${d.id}`}
          >
            <div className="rr-folder-tabs">
              {fields.map((f) => (
                <button
                  key={f.id}
                  type="button"
                  className="rr-folder-tab"
                  aria-pressed={open === f.id}
                  aria-controls={`rr-folder-body-${d.id}`}
                  onClick={() => setOpen(open === f.id ? null : f.id)}
                >
                  <span>{names.field(f.id)}</span>
                  {counts?.get(f.id) ? <span className="rr-num">{compact(counts.get(f.id) ?? 0)}</span> : null}
                </button>
              ))}
            </div>
            <div className="rr-folder-band">
              <div className="rr-folder-head">
                <h3 id={`rr-folder-${d.id}`} className="rr-h3">
                  {names.domain(d.id)}
                </h3>
                <span className="rr-label">
                  {total
                    ? t('rr-folder-count', { defaultValue: '{{n}} papers this quarter', n: num(total) })
                    : t('rr-folder-fields', { defaultValue: '{{n}} fields', n: fields.length })}
                </span>
              </div>
              <div className="rr-folder-body" id={`rr-folder-body-${d.id}`}>
                {isOpen && chosen ? (
                  <div className="rr-folder-body-in">
                    <p className="rr-label">{chosen.code}</p>
                    <p className="rr-folder-name">{names.field(chosen.id)}</p>
                    {counts?.get(chosen.id) ? (
                      <p className="rr-folder-line">
                        {t('rr-folder-field-count', {
                          defaultValue: '{{n}} articles published in the last three months.',
                          n: num(counts.get(chosen.id) ?? 0),
                        })}
                      </p>
                    ) : null}
                    <div className="rr-folder-actions">
                      <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: chosen.slug }} className="rr-btn rr-folder-btn">
                        {t('rr-folder-open', { defaultValue: 'Open the field' })}
                        <ArrowIcon />
                      </Link>
                    </div>
                  </div>
                ) : null}
              </div>
            </div>
          </section>
        );
      })}
    </div>
  );
}
