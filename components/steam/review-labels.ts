import { useTranslation } from 'react-i18next';
import type { SummaryKey } from '@/lib/games/review-extras';

/** The words for a title's overall review label, shared by the reviews card and the store page's summary. */
export function useReviewLabels(): Record<SummaryKey, string> {
  const { t } = useTranslation('games-hub');
  return {
    'very-positive': t('steam-rev-very-positive', { defaultValue: 'Very Positive' }),
    'mostly-positive': t('steam-rev-mostly-positive', { defaultValue: 'Mostly Positive' }),
    mixed: t('steam-rev-mixed', { defaultValue: 'Mixed' }),
    'mostly-negative': t('steam-rev-mostly-negative', { defaultValue: 'Mostly Negative' }),
    'very-negative': t('steam-rev-very-negative', { defaultValue: 'Very Negative' }),
  };
}
