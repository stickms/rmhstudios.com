/**
 * The history filter's entity-type names, translated.
 *
 * `HISTORY_ENTITY_TYPES` in `lib/history/constants.ts` is the list; a key
 * built from a type (`type-${type}`) is invisible to `pnpm i18n:extract`. Each
 * type is written out here as a literal call. The filter used to show the raw
 * ids ("tube_video", "library_doc"); the names are now words a reader uses, under
 * new keys (`kind-<type>`) so no catalog keeps the old ids as translations.
 * `components/history/__tests__/entity-type-labels.test.ts` holds the map
 * equal to the list.
 */
import type { TFunction } from 'i18next';
import type { HistoryEntityType } from '@/lib/history/constants';

/** Translated name per history entity type (namespace `c-history`). */
export function historyEntityTypeLabels(t: TFunction): Record<HistoryEntityType, string> {
  return {
    tube_video: t('kind-tube_video', { ns: 'c-history', defaultValue: 'Videos' }),
    song: t('kind-song', { ns: 'c-history', defaultValue: 'Songs' }),
    game: t('kind-game', { ns: 'c-history', defaultValue: 'Games' }),
    library_doc: t('kind-library_doc', { ns: 'c-history', defaultValue: 'Reading' }),
    news: t('kind-news', { ns: 'c-history', defaultValue: 'News' }),
  };
}
