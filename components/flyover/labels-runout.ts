import type { TFunction } from 'i18next';

/**
 * The run-out's strings (Sprint 16, 19; namespace `flyover`, keys `runout-…`), in the labels pattern: literal `t()` keys
 * with an English default, handed to the engine as `ctx.labels` by `boot.ts`. `lib/flyover` reads them from
 * `ctx.labels`. The page-width label is a template: the drawing fills `{{w}}` with the strip's width in the locale's digits.
 */
export function runoutLabels(t: TFunction): Record<string, string> {
  return {
    'runout-page-width': t('runout-page-width', { ns: 'flyover', defaultValue: 'page W = {{w}} px' }),
    'runout-end': t('runout-end', { ns: 'flyover', defaultValue: 'End of the list' }),
  };
}
