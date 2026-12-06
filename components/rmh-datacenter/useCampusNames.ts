/**
 * The six campuses' human names, in one place.
 *
 * They are spelled out as literal `t()` keys rather than composed from the
 * campus id — `i18next-cli` cannot see through a computed key, so
 * `t(\`campus-${id}-name\`)` never reaches `locales/` and every non-English
 * locale silently serves the English default forever (CLAUDE.md §5b). Every page,
 * the bar and the footer need these names, so they live here.
 */

import { useTranslation } from 'react-i18next';
import type { CampusId } from '@/lib/datacenter/campus-ids';

export function useCampusNames(): Record<CampusId, string> {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    'ash-01': t('fac-ash-name', {
      defaultValue: 'Ashburn, Virginia',
    }),
    'dub-02': t('fac-dub-name', {
      defaultValue: 'Dublin, Ireland',
    }),
    'sin-01': t('fac-sin-name', {
      defaultValue: 'Singapore',
    }),
    'fra-03': t('fac-fra-name', {
      defaultValue: 'Frankfurt, Germany',
    }),
    'pdx-01': t('fac-pdx-name', {
      defaultValue: 'Hillsboro, Oregon',
    }),
    'gru-01': t('fac-gru-name', {
      defaultValue: 'São Paulo, Brazil',
    }),
  };
}
