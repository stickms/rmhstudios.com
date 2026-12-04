import type { TFunction } from 'i18next';

/**
 * The engine's own strings (Sprint 16, 01): the three announcements the polite live region makes. Literal keys with an
 * English default, in the `flyover` namespace, prefixed `engine-`; the engine reads them from `ctx.labels`.
 */
export function flyoverLabels(t: TFunction): Record<string, string> {
  return {
    'engine-on': t('engine-on', { ns: 'flyover', defaultValue: 'Flyover on' }),
    'engine-off': t('engine-off', { ns: 'flyover', defaultValue: 'Flyover off' }),
    'engine-unavailable': t('engine-unavailable', {
      ns: 'flyover',
      defaultValue: 'Flyover is unavailable on this page',
    }),
  };
}
