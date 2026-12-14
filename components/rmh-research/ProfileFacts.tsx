/**
 * 4.1 Fields and places (PR3 F4): what a researcher's OpenAlex record says about where their work falls and where
 * they have been. The field mix and its spread are worked out here, in the worked hand (stroke alone, ∴), with the
 * counts behind every share and the basis said in words; affiliations, years and the claim are the record's, in the
 * stated hand. No score, no rank, no judgement of the person.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { careerSpan, fieldMix, runsText, spread, yearRuns } from '@/lib/rmh-research/profile';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import type { Researcher } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import { useFieldNames } from './labels';
import { Address, Branch, Measure, sectionId, Therefore, Tree } from './notation';

const NS = 'c-rmh-research';

export function ProfileFacts({ person }: { person: Researcher }) {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const names = useFieldNames();
  const mix = fieldMix(person.topics);
  const sp = spread(mix);
  const span = careerSpan(person.worksByYear);
  const affiliations = person.affiliations ?? [];
  const title = t('rr-pf-title', { defaultValue: 'Fields and places' });
  const base = Math.max(1, ...mix.map((m) => m.count));
  const pct = (share: number) => new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 0 }).format(share * 100);
  const even = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(sp.entropy);
  return (
    <section id={sectionId('4.1')} className="rs-sec rs-pf" aria-labelledby="rs-pf-h">
      <div className="rs-sec__head">
        <div className="rr-addressed">
          <Address n="4.1" title={title} />
          <h2 id="rs-pf-h" className="rs-h">
            {title}
          </h2>
        </div>
        <p className="rs-lede">{t('rr-pf-lede', { defaultValue: 'Counted from the OpenAlex record. None of it is a judgement of the researcher.' })}</p>
      </div>
      <div className="rs-sec__body rs-pf__body">
        {mix.length === 0 ? (
          <p className="rs-meta">{t('rr-pf-no-topics', { defaultValue: 'OpenAlex lists no topics for this researcher.' })}</p>
        ) : (
          <div className="rs-pf__mix">
            <h3 className="rs-h3" id="rs-pf-mix-h">
              {t('rr-pf-mix', { defaultValue: 'Field mix' })}
            </h3>
            <Tree as="ol" className="rs-tree rs-pf__tree" lead draw aria-labelledby="rs-pf-mix-h">
              {mix.map((m, i) => {
                const f = fieldById(m.fieldId);
                const name = names.field({ id: m.fieldId, name: m.name });
                return (
                  <Branch key={m.fieldId} order={i}>
                    {f ? (
                      <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: f.slug }} className="rs-topic">
                        {name}
                      </Link>
                    ) : (
                      <span className="rs-topic">{name}</span>
                    )}
                    <Measure value={m.count} base={base} label={name} order={i} showValue={false} />
                    <span className="rs-pf__share">
                      {t('rr-pf-share', {
                        defaultValue: '{{n}} · {{pct}}% of topic assignments',
                        n: fig(m.count),
                        pct: pct(m.share),
                      })}
                    </span>
                  </Branch>
                );
              })}
            </Tree>
            <p className="rs-meta rr-hand-worked rs-pf__basis">
              <Therefore silent />{' '}
              {t('rr-pf-basis', {
                defaultValue:
                  'Counted over the {{n}} topics OpenAlex lists for this researcher. A paper can count toward up to three topics, so the counts add up to more than the papers.',
                n: fig(person.topics.length),
              })}
            </p>
            {person.topics.length >= 3 && sp.fields >= 2 ? (
              <p className="rs-meta rr-hand-worked">
                <Therefore silent />{' '}
                {t('rr-pf-spread', {
                  defaultValue: 'Spread across {{n}} fields, evenness {{e}}: 0 is all in one field and 1 an even split across them.',
                  n: fig(sp.fields),
                  e: even,
                })}
              </p>
            ) : null}
          </div>
        )}

        <div className="rs-pf__record rr-hand-stated">
          {span ? (
            <p className="rs-pf__span">
              {t('rr-pf-span', { defaultValue: 'Publishing from {{from}} to {{to}}', from: span.from, to: span.to })}
              <span className="rs-meta"> {t('rr-pf-span-basis', { defaultValue: '(years with at least one work in OpenAlex)' })}</span>
            </p>
          ) : null}
          {affiliations.length ? (
            <>
              <h3 className="rs-h3" id="rs-pf-aff-h">
                {t('rr-pf-affiliations', { defaultValue: 'Affiliations on record' })}
              </h3>
              <ul className="rs-pf__aff" aria-labelledby="rs-pf-aff-h">
                {affiliations.map((a, i) => (
                  <li key={`${a.institution.id ?? a.institution.name}-${i}`} className="rs-pf__aff-row">
                    <span className="rr-src">
                      <bdi dir="auto">{a.institution.name}</bdi>
                      {a.institution.country ? <span className="rs-meta"> · {a.institution.country}</span> : null}
                    </span>
                    {a.years.length ? <span className="rs-pf__years rr-num">{runsText(yearRuns(a.years).reverse())}</span> : null}
                  </li>
                ))}
              </ul>
            </>
          ) : null}
          {person.claimed ? <p className="rs-meta">{t('rr-pf-claimed', { defaultValue: 'Profile claimed at OpenAlex.' })}</p> : null}
          <p className="rs-meta">
            <a className="rr-link rs-pf__report" href={`https://openalex.org/${person.id}`} target="_blank" rel="noopener">
              {t('rr-pf-report', { defaultValue: 'Report a mix-up at OpenAlex' })}
            </a>
          </p>
        </div>
      </div>
    </section>
  );
}
