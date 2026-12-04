import type { TFunction } from 'i18next';

/**
 * The margin marks' strings (Sprint 16, 08; namespace `flyover-marks`, keys `rulers-…`), in the labels pattern:
 * literal `t()` keys, handed to the engine as `ctx.labels` by `boot.ts`. `lib/flyover` reads them from `ctx.labels`.
 * A callout's name and time are the post's own and never come from here.
 */
export function rulersLabels(t: TFunction): Record<string, string> {
  return {
    'rulers-px-unit': t('rulers-px-unit', { ns: 'flyover-marks', defaultValue: 'px' }),
    'rulers-since-top': t('rulers-since-top', { ns: 'flyover-marks', defaultValue: 'Top' }),
    'rulers-scroll-hint': t('rulers-scroll-hint', { ns: 'flyover-marks', defaultValue: 'Scroll for more' }),
  };
}
