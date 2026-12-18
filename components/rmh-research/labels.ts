/**
 * The names of OpenAlex's 26 fields and 4 domains in the reader's language. Every key is a literal `t()` so the
 * extractor sees it; the English is OpenAlex's own name for the field. A field the table does not know (a future
 * OpenAlex field) shows the name the source sent.
 */
import { useTranslation } from 'react-i18next';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import type { FieldRef, WorkSummary } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import { paperLink } from './paper-link';
import type { LinkTarget } from './paper/lists';

export function useFieldNames() {
  const { t } = useTranslation('c-rmh-research');
  const fields: Record<number, string> = {
    11: t('rr-field-11', { defaultValue: 'Agricultural and Biological Sciences' }),
    12: t('rr-field-12', { defaultValue: 'Arts and Humanities' }),
    13: t('rr-field-13', { defaultValue: 'Biochemistry, Genetics and Molecular Biology' }),
    14: t('rr-field-14', { defaultValue: 'Business, Management and Accounting' }),
    15: t('rr-field-15', { defaultValue: 'Chemical Engineering' }),
    16: t('rr-field-16', { defaultValue: 'Chemistry' }),
    17: t('rr-field-17', { defaultValue: 'Computer Science' }),
    18: t('rr-field-18', { defaultValue: 'Decision Sciences' }),
    19: t('rr-field-19', { defaultValue: 'Earth and Planetary Sciences' }),
    20: t('rr-field-20', { defaultValue: 'Economics, Econometrics and Finance' }),
    21: t('rr-field-21', { defaultValue: 'Energy' }),
    22: t('rr-field-22', { defaultValue: 'Engineering' }),
    23: t('rr-field-23', { defaultValue: 'Environmental Science' }),
    24: t('rr-field-24', { defaultValue: 'Immunology and Microbiology' }),
    25: t('rr-field-25', { defaultValue: 'Materials Science' }),
    26: t('rr-field-26', { defaultValue: 'Mathematics' }),
    27: t('rr-field-27', { defaultValue: 'Medicine' }),
    28: t('rr-field-28', { defaultValue: 'Neuroscience' }),
    29: t('rr-field-29', { defaultValue: 'Nursing' }),
    30: t('rr-field-30', { defaultValue: 'Pharmacology, Toxicology and Pharmaceutics' }),
    31: t('rr-field-31', { defaultValue: 'Physics and Astronomy' }),
    32: t('rr-field-32', { defaultValue: 'Psychology' }),
    33: t('rr-field-33', { defaultValue: 'Social Sciences' }),
    34: t('rr-field-34', { defaultValue: 'Veterinary' }),
    35: t('rr-field-35', { defaultValue: 'Dentistry' }),
    36: t('rr-field-36', { defaultValue: 'Health Professions' }),
  };
  const domains: Record<number, string> = {
    1: t('rr-domain-1', { defaultValue: 'Life Sciences' }),
    2: t('rr-domain-2', { defaultValue: 'Social Sciences' }),
    3: t('rr-domain-3', { defaultValue: 'Physical Sciences' }),
    4: t('rr-domain-4', { defaultValue: 'Health Sciences' }),
  };
  return {
    field: (f: FieldRef | number | null | undefined): string => {
      if (f == null) return '';
      const id = typeof f === 'number' ? f : f.id;
      return fields[id] ?? (typeof f === 'number' ? '' : f.name);
    },
    domain: (id: number): string => domains[id] ?? '',
  };
}

/** The CSS domain key (`data-domain`) for an OpenAlex domain id. */
export function domainKey(id: number | null | undefined): 'physical' | 'life' | 'health' | 'social' | undefined {
  switch (id) {
    case 1:
      return 'life';
    case 2:
      return 'social';
    case 3:
      return 'physical';
    case 4:
      return 'health';
    default:
      return undefined;
  }
}

/** Where a paper's title leads: its sheet, or the index's own page when the site has no safe address for it. */
export function paperTarget(id: string, landing?: string | null): LinkTarget {
  const link = paperLink(id, landing);
  if (!link) return { href: landing && /^https?:\/\//i.test(landing) ? landing : '#' };
  if (link.kind === 'external') return { href: link.href };
  return { to: link.to, params: link.params };
}

/** "Read here", when the site may serve the free copy in its own reader. */
export function readTarget(work: WorkSummary): LinkTarget | null {
  return work.locations.readable && work.id !== '' && isWorkAddress(work.id)
    ? { to: '/rmh-research/read/$paperId', params: { paperId: work.id } }
    : null;
}

/** The typed line of a paper's row: "2024 · Nature · cited by 1,204 · open access". */
export function useWorkLine() {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  return (work: WorkSummary): string =>
    [
      work.retracted ? t('rr-row-retracted', { defaultValue: 'Retracted' }) : null,
      work.year ? String(work.year) : null,
      work.venue,
      t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(work.citedBy) }),
      work.locations.isOpenAccess ? t('pp-open-access-line', { defaultValue: 'open access' }) : null,
    ]
      .filter(Boolean)
      .join(' · ');
}
