/**
 * Fields and places (PR3 F4): what a researcher's OpenAlex record says about where their work falls and where they
 * have been, as a part of their sheet. The field mix and its spread are worked out here, with the counts behind every
 * share and the basis said in words; affiliations, years and the claim are the record's. No score, no rank, no
 * judgement of the person.
 */
import { useTranslation } from 'react-i18next';
import { careerSpan, fieldMix, runsText, spread, yearRuns } from '@/lib/rmh-research/profile';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import type { Researcher } from '@/lib/rmh-research/scholar/types';
import { Bars, Record, type RecordRow } from './paper/lists';
import { Part } from './paper/Sheet';
import { useFig } from './fig';
import { useFieldNames } from './labels';

const NS = 'c-rmh-research';

export function ProfileFacts({ person }: { person: Researcher }) {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const names = useFieldNames();
  const mix = fieldMix(person.topics);
  const sp = spread(mix);
  const span = careerSpan(person.worksByYear);
  const affiliations = person.affiliations ?? [];
  const even = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(sp.entropy);
  if (!mix.length && !span && !affiliations.length) return null;
  const rows: RecordRow[] = [];
  if (span) {
    rows.push({
      label: t('pp-pf-span-label', { defaultValue: 'Publishing' }),
      value: t('rr-pf-span', { defaultValue: 'Publishing from {{from}} to {{to}}', from: span.from, to: span.to }),
      typed: true,
    });
  }
  if (affiliations.length) {
    rows.push({
      label: t('rr-pf-affiliations', { defaultValue: 'Affiliations on record' }),
      value: (
        <ul className="pp-rs-list">
          {affiliations.map((a, i) => (
            <li key={`${a.institution.id ?? a.institution.name}-${i}`} className="pp-rs-aff">
              <span>
                <bdi dir="auto">{a.institution.name}</bdi>
                {a.institution.country ? <span className="pp-rs-sub"> · {a.institution.country}</span> : null}
              </span>
              {a.years.length ? <span className="pp-data pp-rs-n">{runsText(yearRuns(a.years).reverse())}</span> : null}
            </li>
          ))}
        </ul>
      ),
    });
  }
  if (person.claimed) rows.push({ label: t('pp-pf-claimed-label', { defaultValue: 'Profile' }), value: t('rr-pf-claimed', { defaultValue: 'Profile claimed at OpenAlex.' }) });
  return (
    <Part label={t('rr-pf-title', { defaultValue: 'Fields and places' })} id="fields-and-places">
      {mix.length ? (
        <>
          <Bars
            layout="across"
            unit={t('pp-pf-unit', { defaultValue: 'Topic assignments' })}
            labelHeading={t('pp-pf-col-field', { defaultValue: 'Field' })}
            format={fig}
            series={[
              {
                name: t('pp-pf-unit', { defaultValue: 'Topic assignments' }),
                values: mix.map((m) => {
                  const f = fieldById(m.fieldId);
                  return {
                    label: names.field({ id: m.fieldId, name: m.name }),
                    value: m.count,
                    link: f ? { to: '/rmh-research/fields/$fieldId', params: { fieldId: f.slug } } : undefined,
                  };
                }),
              },
            ]}
            caption={t('pp-pf-caption', {
              defaultValue: 'Counted over the {{n}} topics OpenAlex lists for this researcher. A paper can count toward up to three topics, so the counts add up to more than the papers.',
              n: fig(person.topics.length),
            })}
          />
          {person.topics.length >= 3 && sp.fields >= 2 ? (
            <p className="pp-note">
              {t('pp-pf-spread', {
                defaultValue: 'Spread across {{n}} fields, evenness {{e}}. 0 is all in one field and 1 an even split across them.',
                n: fig(sp.fields),
                e: even,
              })}
            </p>
          ) : null}
        </>
      ) : null}
      {rows.length ? <Record rows={rows} /> : null}
      <p>
        <a className="pp-link" href={`https://openalex.org/${person.id}`} target="_blank" rel="noopener noreferrer">
          {t('rr-pf-report', { defaultValue: 'Report a mix-up at OpenAlex' })}
        </a>
      </p>
    </Part>
  );
}
