/**
 * Facts about a researcher from Wikidata (matched by their ORCID or OpenAlex id, never by name) and their institutions
 * from ROR, set as rows of their record. Asked for in the browser only, after the page is up; when neither source
 * knows them, or Wikidata does not answer, nothing is drawn. Each fact names where it came from.
 */
import { useQuery } from '@tanstack/react-query';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import { researcherFactsQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { ResearcherFacts as Facts } from '@/lib/rmh-research/scholar/types';
import { Record, type RecordRow } from './paper/lists';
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

/** True when the sources gave something worth rows. */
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
  const rows: RecordRow[] = [];
  const add = (label: string, items: readonly string[]) => {
    if (items.length) rows.push({ label, value: <bdi dir="auto">{items.join('; ')}</bdi> });
  };
  if (w) {
    add(t('rr-rs-fields-of-work', { defaultValue: 'Fields of work' }), w.fieldsOfWork);
    add(t('rr-rs-employers', { defaultValue: 'Employers' }), w.employers);
    add(t('rr-rs-awards', { defaultValue: 'Awards' }), awards);
    add(t('rr-rs-education', { defaultValue: 'Educated at' }), w.educatedAt);
  }
  if (facts.institutions.length) {
    rows.push({
      label: t('rr-rs-institutions', { defaultValue: 'Institutions' }),
      value: (
        <ul className="pp-rs-list">
          {facts.institutions.map((inst) => (
            <li key={inst.ror} className="pp-rs-fact">
              <span>
                {inst.website && /^https?:\/\//i.test(inst.website) ? (
                  <a className="pp-link" href={inst.website} target="_blank" rel="noopener noreferrer">
                    <bdi dir="auto">{inst.name}</bdi>
                  </a>
                ) : (
                  <bdi dir="auto">{inst.name}</bdi>
                )}
              </span>
              <span className="pp-rs-sub">
                {[
                  inst.country ? countryName(inst.country, i18n.language) : null,
                  inst.established,
                  list(inst.types.map((type) => rorType(t, type)).filter((x): x is string => !!x)),
                ]
                  .filter(Boolean)
                  .join(' · ')}
                {' · '}
                <a className="pp-link" href={inst.url} target="_blank" rel="noopener noreferrer">
                  {t('rr-rs-from-ror', { defaultValue: 'From ROR' })}
                </a>
              </span>
            </li>
          ))}
        </ul>
      ),
    });
  }
  if (w) {
    rows.push({
      label: t('pp-rs-source', { defaultValue: 'Source' }),
      value: (
        <a className="pp-link" href={w.url} target="_blank" rel="noopener noreferrer">
          {t('rr-rs-from-wikidata', { defaultValue: 'From Wikidata' })}
        </a>
      ),
    });
  }
  return <Record rows={rows} className="pp-rs-sep" />;
}
