import type { TFunction } from 'i18next';

/**
 * The people and discovery surfaces' strings (Sprint 16, 21; namespace `flyover-feed`, keys `people-…`): the name of a
 * follow list's letter band. Literal keys with an English default, handed to the engine as `ctx.labels`. The template
 * keeps its `{{letter}}` placeholder (the variable is its own name), and the band source fills in each letter.
 */
export function peopleLabels(t: TFunction): Record<string, string> {
  return {
    'people-band-letter': t('people-band-letter', {
      ns: 'flyover-feed',
      letter: '{{letter}}',
      defaultValue: '{{letter}}',
    }),
  };
}
