import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { MedSchoolDetailDto } from '../medschools.contract';

/**
 * Interview format and type as wash-coloured tiles, then the school's own website, admissions and combined-degree
 * pages as wash-coloured link buttons (degree and place sit under the title).
 */
export function SchoolFacts({ school }: { school: MedSchoolDetailDto['school'] }) {
  const { t } = useTranslation('medschools');
  const rows: { key: string; label: string; value: ReactNode }[] = [];
  if (school.interviewFormat) {
    rows.push({
      key: 'format',
      label: t('school-fact-format', { defaultValue: 'Interview format' }),
      value: school.interviewFormat,
    });
  }
  if (school.interviewType) {
    rows.push({
      key: 'type',
      label: t('school-fact-type', { defaultValue: 'Interview type' }),
      value: school.interviewType,
    });
  }
  const isDo = school.degree === 'DO';
  // The school's own pages are buttons that open the page: the label alone, the address is the link's.
  const links: { key: string; label: string; url: string }[] = [];
  if (school.website) {
    links.push({
      key: 'website',
      label: t('school-fact-website', { defaultValue: 'Website' }),
      url: school.website,
    });
  }
  if (school.admissionsUrl) {
    links.push({
      key: 'admissions',
      label: isDo
        ? t('school-fact-admissions-do', { defaultValue: 'DO admissions' })
        : t('school-fact-admissions-md', { defaultValue: 'MD admissions' }),
      url: school.admissionsUrl,
    });
  }
  if (school.mdphdUrl) {
    links.push({
      key: 'mdphd',
      label: isDo
        ? t('school-fact-mdphd-do', { defaultValue: 'DO-PhD program' })
        : t('school-fact-mdphd-md', { defaultValue: 'MD-PhD program' }),
      url: school.mdphdUrl,
    });
  }
  if (rows.length === 0 && links.length === 0) return null;
  return (
    <div className="medapp-facts">
      {rows.length > 0 ? (
        <dl className="medapp-tiles">
          {rows.map((r) => (
            <div key={r.key} className="medapp-tile">
              <dt>{r.label}</dt>
              <dd>{r.value}</dd>
            </div>
          ))}
        </dl>
      ) : null}
      {links.length > 0 ? (
        <ul className="medapp-tilelinks">
          {links.map((l) => (
            <li key={l.key}>
              <a className="medapp-tilelink" href={l.url} target="_blank" rel="noopener noreferrer">
                {l.label}
              </a>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
