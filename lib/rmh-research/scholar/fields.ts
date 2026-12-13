/**
 * The field map of the live index: OpenAlex's four domains and their 26
 * fields (ids 11 to 36). The taxonomy is OpenAlex's own (it follows the
 * Scopus subject areas), fixed, and small enough to ship to the client, so a
 * field page, a chip or the folder tabs never wait on a request for it.
 *
 * Client-safe. The UI runs every name through `t()`; the English here is what
 * the sources call each field and what the server matches against.
 */
import type { DomainId, FieldRef } from './types';

export interface Domain {
  id: DomainId;
  slug: 'life' | 'social' | 'physical' | 'health';
  name: string;
}

export interface Field extends FieldRef {
  slug: string;
  /** Four-letter mono code shown on chips and tabs. */
  code: string;
  domain: DomainId;
}

/** Display order on the site: the physical world, life, health, then people. */
export const DOMAINS: readonly Domain[] = [
  { id: 3, slug: 'physical', name: 'Physical Sciences' },
  { id: 1, slug: 'life', name: 'Life Sciences' },
  { id: 4, slug: 'health', name: 'Health Sciences' },
  { id: 2, slug: 'social', name: 'Social Sciences' },
];

export const FIELDS: readonly Field[] = [
  { id: 26, slug: 'mathematics', code: 'MATH', name: 'Mathematics', domain: 3 },
  { id: 31, slug: 'physics-astronomy', code: 'PHYS', name: 'Physics and Astronomy', domain: 3 },
  { id: 16, slug: 'chemistry', code: 'CHEM', name: 'Chemistry', domain: 3 },
  { id: 17, slug: 'computer-science', code: 'COMP', name: 'Computer Science', domain: 3 },
  { id: 22, slug: 'engineering', code: 'ENGI', name: 'Engineering', domain: 3 },
  { id: 25, slug: 'materials-science', code: 'MATE', name: 'Materials Science', domain: 3 },
  { id: 15, slug: 'chemical-engineering', code: 'CENG', name: 'Chemical Engineering', domain: 3 },
  { id: 21, slug: 'energy', code: 'ENER', name: 'Energy', domain: 3 },
  { id: 19, slug: 'earth-planetary', code: 'EART', name: 'Earth and Planetary Sciences', domain: 3 },
  { id: 23, slug: 'environmental-science', code: 'ENVI', name: 'Environmental Science', domain: 3 },
  {
    id: 13,
    slug: 'biochemistry-genetics',
    code: 'BIOC',
    name: 'Biochemistry, Genetics and Molecular Biology',
    domain: 1,
  },
  { id: 11, slug: 'agriculture-biology', code: 'AGRI', name: 'Agricultural and Biological Sciences', domain: 1 },
  { id: 24, slug: 'immunology-microbiology', code: 'IMMU', name: 'Immunology and Microbiology', domain: 1 },
  { id: 28, slug: 'neuroscience', code: 'NEUR', name: 'Neuroscience', domain: 1 },
  { id: 30, slug: 'pharmacology', code: 'PHAR', name: 'Pharmacology, Toxicology and Pharmaceutics', domain: 1 },
  { id: 27, slug: 'medicine', code: 'MEDI', name: 'Medicine', domain: 4 },
  { id: 29, slug: 'nursing', code: 'NURS', name: 'Nursing', domain: 4 },
  { id: 36, slug: 'health-professions', code: 'HEAL', name: 'Health Professions', domain: 4 },
  { id: 35, slug: 'dentistry', code: 'DENT', name: 'Dentistry', domain: 4 },
  { id: 34, slug: 'veterinary', code: 'VETE', name: 'Veterinary', domain: 4 },
  { id: 32, slug: 'psychology', code: 'PSYC', name: 'Psychology', domain: 2 },
  { id: 33, slug: 'social-sciences', code: 'SOCI', name: 'Social Sciences', domain: 2 },
  { id: 20, slug: 'economics-finance', code: 'ECON', name: 'Economics, Econometrics and Finance', domain: 2 },
  { id: 14, slug: 'business-management', code: 'BUSI', name: 'Business, Management and Accounting', domain: 2 },
  { id: 18, slug: 'decision-sciences', code: 'DECI', name: 'Decision Sciences', domain: 2 },
  { id: 12, slug: 'arts-humanities', code: 'ARTS', name: 'Arts and Humanities', domain: 2 },
];

const BY_ID = new Map(FIELDS.map((f) => [f.id, f]));
const BY_SLUG = new Map(FIELDS.map((f) => [f.slug, f]));

export function fieldById(id: number | null | undefined): Field | null {
  return id == null ? null : (BY_ID.get(id) ?? null);
}

export function fieldBySlug(slug: string): Field | null {
  return BY_SLUG.get(slug) ?? null;
}

export function fieldsInDomain(domain: DomainId): Field[] {
  return FIELDS.filter((f) => f.domain === domain);
}

export function domainOf(field: FieldRef | null | undefined): Domain | null {
  const f = fieldById(field?.id);
  return f ? (DOMAINS.find((d) => d.id === f.domain) ?? null) : null;
}

/**
 * The twelve field slugs of the retired house archive, mapped to the OpenAlex
 * field that took each one over, so an old link lands on a live field page.
 */
export const LEGACY_FIELD_SLUGS: Readonly<Record<string, string>> = {
  mathematics: 'mathematics',
  physics: 'physics-astronomy',
  chemistry: 'chemistry',
  biology: 'biochemistry-genetics',
  medicine: 'medicine',
  neuroscience: 'neuroscience',
  psychology: 'psychology',
  earth: 'earth-planetary',
  astronomy: 'physics-astronomy',
  'computer-science': 'computer-science',
  engineering: 'engineering',
  'social-sciences': 'social-sciences',
};

/** Parse an OpenAlex field URL or id (`https://openalex.org/fields/17`, `fields/17`, `17`) to a field id. */
export function parseFieldId(raw: string | null | undefined): number | null {
  if (!raw) return null;
  const m = /(\d+)\s*$/.exec(raw);
  const id = m ? Number(m[1]) : NaN;
  return BY_ID.has(id) ? id : null;
}
