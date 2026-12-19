/**
 * /rmh-research/authors: the researchers whose r-index has been measured here, highest first, as a place on the silo
 * wall. The answer of the list and the words go to `researchersPlace` (researchers-place.ts), which makes the `Place`;
 * `PlaceSheet` draws it as the document and publishes it to the room.
 *
 * What only the document has (the room never shows it, and PlaceSheet does not render it while the room runs): the
 * way to find any researcher by name, and the field picker that narrows the measured list.
 */
import { getRouteApi } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { registerQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { useFig } from '../fig';
import { useFieldNames } from '../labels';
import PlaceSheet from '../paper/PlaceSheet';
import { RegisterExtras } from '../RegisterPage';
import { researchersPlace } from './researchers-place';

const route = getRouteApi('/rmh-research/authors/');

export default function ResearchersPlace() {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const names = useFieldNames();
  const s = route.useSearch();
  const page = s.page ?? 1;
  const reg = useQuery(registerQueryOptions(s.field, page));
  const title = t('pp-rg-title', { defaultValue: 'Researchers' });

  const place = researchersPlace(
    { field: s.field, page, data: reg.data ?? null, status: reg.status },
    {
      title,
      line: (total) => (total === null ? '' : total === 0 ? '' : t('pp-rg-typed', { defaultValue: '{{n}} measured', n: fig(total) })),
      lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
      fields: t('pp-fields-title', { defaultValue: 'Fields' }),
      reports: t('pp-nav-reports', { defaultValue: 'Reports' }),
      fieldKind: t('pp-rg-field', { defaultValue: 'Field' }),
      researcher: t('pp-rs-kind', { defaultValue: 'Researcher' }),
      r: (r) => t('pp-silo-r-value', { defaultValue: 'r {{r}}', r: fig(r) }),
      counts: (h, works) =>
        [
          h != null ? t('pp-rs-h-typed', { defaultValue: 'h {{n}}', n: fig(h) }) : null,
          t('pp-works-count', { defaultValue: '{{n}} works', n: fig(works) }),
        ]
          .filter(Boolean)
          .join(' · '),
      field: (id) => names.field(id),
      range: (from, to) => t('pp-pl-rs-range', { defaultValue: 'Researchers {{from}} to {{to}}', from: fig(from), to: fig(to) }),
      failed: t('pp-pl-rg-failed', { defaultValue: 'The list of researchers did not load. Try again.' }),
      empty: (fieldName) =>
        fieldName
          ? t('pp-rg-empty-field', { defaultValue: 'Nobody measured in {{field}} yet.', field: fieldName })
          : t('pp-rg-empty', { defaultValue: 'Nobody measured in this field yet.' }),
    },
  );

  return (
    <PlaceSheet
      place={place}
      listLabel={title}
      retry={() => void reg.refetch()}
      extra={<RegisterExtras field={s.field} />}
    />
  );
}
