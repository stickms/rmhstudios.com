import type { TFunction } from 'i18next';

/**
 * The wireframe models' strings (Sprint 16, 18; namespace `flyover-marks`, keys `models-…`): the name of each of the eight
 * drawings, kept for the debug panel and the canvas's `data-fly-name` only (the drawings themselves are decorative and
 * hidden from assistive technology). The kiosk's sign is the site's name, a name, and is not here. Literal keys with an
 * English default, handed to the engine as `ctx.labels`.
 */
export function modelsLabels(t: TFunction): Record<string, string> {
  return {
    'models-arcade': t('models-arcade', { ns: 'flyover-marks', defaultValue: 'Arcade cabinet' }),
    'models-record': t('models-record', { ns: 'flyover-marks', defaultValue: 'Record player' }),
    'models-desk': t('models-desk', { ns: 'flyover-marks', defaultValue: 'Studio desk' }),
    'models-bookshelf': t('models-bookshelf', { ns: 'flyover-marks', defaultValue: 'Bookshelf' }),
    'models-camera': t('models-camera', { ns: 'flyover-marks', defaultValue: 'Camera on a tripod' }),
    'models-coatstand': t('models-coatstand', { ns: 'flyover-marks', defaultValue: 'Coat stand with headphones' }),
    'models-kiosk': t('models-kiosk', { ns: 'flyover-marks', defaultValue: 'Kiosk' }),
    'models-plant': t('models-plant', { ns: 'flyover-marks', defaultValue: 'Plant' }),
  };
}
