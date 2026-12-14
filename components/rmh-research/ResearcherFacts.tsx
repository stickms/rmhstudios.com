/**
 * Facts about a researcher from Wikidata (matched by their ORCID or OpenAlex id, never by name) and their institutions
 * from ROR, in the rail of their page. Asked for in the browser only, after the page is up; when neither source knows
 * them, or Wikidata does not answer, the panel is simply not there. Each fact names where it came from.
 */
import { useQuery } from '@tanstack/react-query';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import { researcherFactsQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { ResearcherFacts as Facts } from '@/lib/rmh-research/scholar/types';
import { useListFormat } from './shared';

/** A ROR organisation type (ROR's own English slug) in the reader's language; an unknown slug is left out. */
function rorType(t: TFunction<'c-rmh-research'>, type: string): string | null {
  switch (type) {
    case 'education':
      return t('rr-ror-education', { defaultValue: 'Education' });
    case 'funder':
      return t('rr-ror-funder', { defaultValue: 'Funder' });
    case 'healthcare':
      return t('rr-ror-healthcare', { defaultValue: 'Healthcare' });
    case 'company':
      return t('rr-ror-company', { defaultValue: 'Company' });
    case 'archive':
      return t('rr-ror-archive', { defaultValue: 'Archive' });
    case 'nonprofit':
      return t('rr-ror-nonprofit', { defaultValue: 'Nonprofit' });
    case 'government':
      return t('rr-ror-government', { defaultValue: 'Government' });
    case 'facility':
      return t('rr-ror-facility', { defaultValue: 'Facility' });
    case 'other':
      return t('rr-ror-other', { defaultValue: 'Other' });
    default:
      return null;
  }
}

/** A country's name in the reader's language from its ISO code, or the code when the runtime has no name for it. */
function countryName(code: string, lang: string): string {
  try {
    return new Intl.DisplayNames([lang], { type: 'region' }).of(code.toUpperCase()) ?? code;
  } catch {
    return code;
  }
}

/** The language Wikidata labels the facts in: the reader's base language (`pt` from `pt-BR`). */
function labelLanguage(lang: string): string {
  const base = (lang || 'en').split('-')[0]?.toLowerCase() ?? 'en';
  return /^[a-z]{2,3}$/.test(base) ? base : 'en';
}

function FactList({ id, label, items }: { id: string; label: string; items: readonly string[] }) {
  if (!items.length) return null;
  return (
    <div className="rs-fact">
      <h3 id={id} className="rr-label">
        {label}
      </h3>
      <ul aria-labelledby={id} className="rs-fact-list rr-src">
        {items.map((v, i) => (
          <li key={`${v}-${i}`}>{v}</li>
        ))}
      </ul>
    </div>
  );
}

/** True when the sources gave something worth a panel. */
function hasFacts(f: Facts | null | undefined): f is Facts {
  if (!f) return false;
  const w = f.wikidata;
  return f.institutions.length > 0 || (!!w && w.fieldsOfWork.length + w.employers.length + w.awards.length + w.educatedAt.length > 0);
}

export function ResearcherFacts({ authorId }: { authorId: string }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const q = useQuery(researcherFactsQueryOptions(authorId, labelLanguage(i18n.language)));
  const list = useListFormat();
  const facts = q.data?.facts;
  if (!hasFacts(facts)) return null;
  const w = facts.wikidata;
  const awards = (w?.awards ?? []).map((a) => (a.year ? `${a.label} (${a.year})` : a.label));
  return (
    <section className="rr-panel rs-facts" aria-labelledby="rs-facts">
      <h2 id="rs-facts" className="rr-label">
        {t('rr-rs-facts', { defaultValue: 'Facts' })}
      </h2>
      {w ? (
        <div className="rs-fact-group">
          <FactList id="rs-f-fields" label={t('rr-rs-fields-of-work', { defaultValue: 'Fields of work' })} items={w.fieldsOfWork} />
          <FactList id="rs-f-employers" label={t('rr-rs-employers', { defaultValue: 'Employers' })} items={w.employers} />
          <FactList id="rs-f-awards" label={t('rr-rs-awards', { defaultValue: 'Awards' })} items={awards} />
          <FactList id="rs-f-education" label={t('rr-rs-education', { defaultValue: 'Educated at' })} items={w.educatedAt} />
          <p className="rr-meta rs-fact-source">
            <a className="rr-link" href={w.url} target="_blank" rel="noopener">
              {t('rr-rs-from-wikidata', { defaultValue: 'From Wikidata' })}
            </a>
          </p>
        </div>
      ) : null}
      {facts.institutions.length ? (
        <div className="rs-fact">
          <h3 id="rs-f-institutions" className="rr-label">
            {t('rr-rs-institutions', { defaultValue: 'Institutions' })}
          </h3>
          <ul aria-labelledby="rs-f-institutions" className="rs-inst-list">
            {facts.institutions.map((inst) => (
              <li key={inst.ror} className="rs-inst">
                <p className="rs-inst-name rr-src">
                  {inst.website && /^https?:\/\//i.test(inst.website) ? (
                    <a className="rr-link" href={inst.website} target="_blank" rel="noopener">
                      {inst.name}
                    </a>
                  ) : (
                    inst.name
                  )}
                </p>
                <p className="rr-meta">
                  {[
                    inst.country ? countryName(inst.country, i18n.language) : null,
                    inst.established,
                    list(inst.types.map((type) => rorType(t, type)).filter((x): x is string => !!x)),
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </p>
                <p className="rr-meta rs-fact-source">
                  <a className="rr-link" href={inst.url} target="_blank" rel="noopener">
                    {t('rr-rs-from-ror', { defaultValue: 'From ROR' })}
                  </a>
                </p>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </section>
  );
}
