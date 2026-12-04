import type { TFunction } from 'i18next';

/**
 * The wireframe solids' names (Sprint 16, 16; namespace `flyover-marks`, keys `solids-…`), in the labels pattern: literal
 * `t()` keys, handed to the engine as `ctx.labels` by `boot.ts`; `lib/flyover` reads them from `ctx.labels`. The
 * dimensions beside a name are symbols and numbers (the family formats the numbers for the page's locale), so no
 * other string is needed.
 */
export function solidsLabels(t: TFunction): Record<string, string> {
  return {
    'solids-torus': t('solids-torus', { ns: 'flyover-marks', defaultValue: 'Torus' }),
    'solids-icosahedron': t('solids-icosahedron', { ns: 'flyover-marks', defaultValue: 'Icosahedron' }),
    'solids-trefoil': t('solids-trefoil', { ns: 'flyover-marks', defaultValue: 'Trefoil' }),
    'solids-sphere': t('solids-sphere', { ns: 'flyover-marks', defaultValue: 'Sphere' }),
    'solids-mobius': t('solids-mobius', { ns: 'flyover-marks', defaultValue: 'Möbius strip' }),
    'solids-helix': t('solids-helix', { ns: 'flyover-marks', defaultValue: 'Helix' }),
    'solids-saddle': t('solids-saddle', { ns: 'flyover-marks', defaultValue: 'Saddle' }),
    'solids-tesseract': t('solids-tesseract', { ns: 'flyover-marks', defaultValue: 'Tesseract' }),
    'solids-klein': t('solids-klein', { ns: 'flyover-marks', defaultValue: 'Klein bottle' }),
    'solids-bead': t('solids-bead', { ns: 'flyover-marks', defaultValue: 'Spine bead' }),
  };
}
