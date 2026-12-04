import type { TFunction } from 'i18next';
import { feedKickerLabel } from '@/components/feed/kicker-labels';

/**
 * The node graphs' and the map's strings (Sprint 16, 15; namespace `flyover-marks`, keys `graphs-…`), in the labels
 * pattern: literal `t()` keys, handed to the engine as `ctx.labels` by `boot.ts`. `lib/flyover` reads them from
 * `ctx.labels`. The curve names on the plot are symbols and not translated; the kind of a card is the kicker the row
 * itself prints, and a person's post is named through `feedKickerLabel` (namespace `feed`), as the row does.
 */
export function graphsLabels(t: TFunction): Record<string, string> {
  return {
    'graphs-map-title': t('graphs-map-title', { ns: 'flyover-marks', defaultValue: 'On this page' }),
    'graphs-kind-rmhark': feedKickerLabel(t, 'rmhark') ?? 'Rmhark',
  };
}
