/**
 * The two places whose sprints have not landed yet (the reports and a researcher's papers): a `PlaceSheet` in its
 * loading state, so the address exists, the wall hangs a title and blank sheets, and the way back works. Each sprint
 * replaces its stub with the real place (a builder and its page) and deletes its export here.
 */
import { useParams } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import PlaceSheet from '../paper/PlaceSheet';
import { rankOf } from '../silo/place';
import type { Place } from '../silo/silo-types';

function useLoadingPlace(id: string, title: string, neighbours: Pick<Place, 'prev' | 'next'> = {}): Place {
  const { t } = useTranslation('c-rmh-research');
  return {
    id,
    title,
    line: '',
    back: [{ href: '/rmh-research', title: t('lk-crumb-home', { defaultValue: 'RMH Research' }) }],
    ...neighbours,
    sheets: [],
    state: 'loading',
    rank: rankOf(id),
  };
}

export function ReportsStub() {
  const { t } = useTranslation('c-rmh-research');
  const place = useLoadingPlace('/rmh-research/reports', t('pp-nav-reports', { defaultValue: 'Reports' }), {
    prev: { href: '/rmh-research/authors', title: t('pp-nav-register', { defaultValue: 'Researchers' }) },
    next: { href: '/rmh-research/read', title: t('pp-nav-reader', { defaultValue: 'Free to read' }) },
  });
  return <PlaceSheet place={place} />;
}

export function WorksStub() {
  const { t } = useTranslation('c-rmh-research');
  const { authorId } = useParams({ strict: false }) as { authorId?: string };
  const place = useLoadingPlace(`/rmh-research/authors/${authorId ?? ''}/works`, t('pp-pl-works', { defaultValue: 'Papers' }));
  return <PlaceSheet place={place} />;
}
