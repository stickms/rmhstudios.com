import type { TFunction } from 'i18next';

/**
 * The engineering marks' and the inspector's strings (Sprint 16, 13; namespace `flyover-marks`, keys `marks-…`), in the
 * labels pattern: literal `t()` keys, handed to the engine as `ctx.labels` by `boot.ts`. Each is a template whose names
 * (`{{w}}`, `{{h}}`, `{{deg}}`, `{{family}}`, `{{size}}`, `{{lh}}`, `{{weight}}`) the drawing fills in with the page's
 * locale digits, so they are left whole here. The axis names (x(t), y(t), z(t), Δx) are notation, not words.
 */
export function marksLabels(t: TFunction): Record<string, string> {
  return {
    'marks-size': t('marks-size', { ns: 'flyover-marks', defaultValue: '{{w}} × {{h}} px' }),
    'marks-type': t('marks-type', { ns: 'flyover-marks', defaultValue: '{{family}} {{size}}/{{lh}} · {{weight}}' }),
    'marks-angle': t('marks-angle', { ns: 'flyover-marks', defaultValue: 'θ {{deg}}°' }),
    'marks-width': t('marks-width', { ns: 'flyover-marks', defaultValue: '{{w}} px' }),
  };
}
