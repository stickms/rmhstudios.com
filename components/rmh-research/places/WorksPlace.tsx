/**
 * /rmh-research/authors/$authorId/works: one researcher's papers as a place on the silo wall, reached from the
 * researcher's record by "Papers". The answer and the words go to `worksPlace` (works-place.ts), which makes the
 * `Place`; `PlaceSheet` draws it as the document and publishes it to the room. The order and the pages are in the
 * address (`?sort=newest`, `?page=2`), so the list can be linked and the wall and the document are one list.
 *
 * The document has nothing the wall lacks: the order is a choice sheet, the pages are the doors, and the researcher's
 * record is the way back.
 */
import { getRouteApi } from '@tanstack/react-router';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { researcherQueryOptions, researcherWorksQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { useFig } from '../fig';
import { useFieldNames } from '../labels';
import PlaceSheet from '../paper/PlaceSheet';
import { worksPlace } from './works-place';

const route = getRouteApi('/rmh-research/authors/$authorId_/works');

export default function WorksPlace() {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const names = useFieldNames();
  const { authorId } = route.useParams();
  const s = route.useSearch();
  const order = s.sort ?? 'cited';
  const page = s.page ?? 1;
  const who = useQuery(researcherQueryOptions(authorId));
  const list = useQuery({ ...researcherWorksQueryOptions(authorId, page, order), placeholderData: keepPreviousData });
  const name = who.data?.researcher.name ?? '';
  const title = t('pp-pl-works', { defaultValue: 'Papers' });

  const place = worksPlace(
    { authorId, order, page, data: list.data ?? null, status: list.status },
    {
      title,
      name,
      line: (total, top) =>
        [
          name,
          top
            ? t('pp-pl-works-top', { defaultValue: 'The ten most cited papers' })
            : total
              ? t('pp-pl-works-count', { defaultValue: '{{n}} papers', n: fig(total) })
              : null,
        ]
          .filter(Boolean)
          .join(' · '),
      researcher: t('pp-rs-kind', { defaultValue: 'Researcher' }),
      researchers: t('pp-rg-title', { defaultValue: 'Researchers' }),
      lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
      paper: t('rr-kind-paper', { defaultValue: 'Paper' }),
      untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
      etAl: t('rr-et-al', { defaultValue: 'et al.' }),
      order: t('rr-sr-sort', { defaultValue: 'Order' }),
      cited: t('rr-sr-cited', { defaultValue: 'Most cited' }),
      newest: t('rr-sr-newest', { defaultValue: 'Newest' }),
      range: (from, to) => t('pp-pl-works-range', { defaultValue: 'Papers {{from}} to {{to}}', from: fig(from), to: fig(to) }),
      fieldName: (id, fallback) => names.field(id) || fallback,
      failed: t('pp-rs-works-failed', { defaultValue: 'The index did not answer, so the works are missing.' }),
      none: t('pp-rs-works-none', { defaultValue: 'The index lists no works for this researcher.' }),
    },
  );

  return <PlaceSheet place={place} retry={() => void list.refetch()} />;
}
