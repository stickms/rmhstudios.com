import type { TFunction } from 'i18next';

/**
 * The reading surfaces' strings (Sprint 16, 26; namespace `flyover-feed`, keys `reading-…`): the name of the band that
 * holds an article's opening, above its first section. Literal keys with an English default, handed to the engine as
 * `ctx.labels`; the band source reads the same table through `setSectionBandLabels`.
 */
export function readingLabels(t: TFunction): Record<string, string> {
  return {
    'reading-band-intro': t('reading-band-intro', { ns: 'flyover-feed', defaultValue: 'Introduction' }),
  };
}
