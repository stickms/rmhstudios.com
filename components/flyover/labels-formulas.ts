import type { TFunction } from 'i18next';

/**
 * The formulas' strings (Sprint 16, 14; namespace `flyover-marks`, keys `formulas-…`), in the labels pattern: literal
 * `t()` keys, handed to the engine as `ctx.labels` by `boot.ts`; `lib/flyover` reads them from `ctx.labels`. None of the
 * formulas themselves are words, so only the two inspector readouts that carry a symbol and a template are here. The
 * variables are filled in by the family with the page's locale digits.
 */
export function formulasLabels(t: TFunction): Record<string, string> {
  return {
    'formulas-readout-angle': t('formulas-readout-angle', { ns: 'flyover-marks', defaultValue: 'Y = {{deg}}°' }),
    'formulas-readout-exp': t('formulas-readout-exp', {
      ns: 'flyover-marks',
      defaultValue: 'exp({{arg}}) ≈ {{value}}',
    }),
  };
}
