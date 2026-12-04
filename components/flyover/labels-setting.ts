import type { TFunction } from 'i18next';

/**
 * The flyover setting's strings (Sprint 16, 03; namespace `flyover-settings`, keys `setting-…`), in the labels pattern:
 * literal `t()` keys, handed to the engine as `ctx.labels` by `boot.ts`. The engine announces the page toggle through
 * its live region with these (FR-11). The Appearance row, the dock button and the shortcut's help row read the same
 * keys through `useTranslation('flyover-settings')`, and the shortcut's label is declared here because the extractor
 * cannot see the registry's `labelKey`.
 */
export function settingLabels(t: TFunction): Record<string, string> {
  return {
    'setting-announce-on': t('setting-announce-on', {
      ns: 'flyover-settings',
      defaultValue: 'Flyover on for this page',
    }),
    'setting-announce-off': t('setting-announce-off', {
      ns: 'flyover-settings',
      defaultValue: 'Flat page for this page',
    }),
    'setting-announce-reduced-motion': t('setting-announce-reduced-motion', {
      ns: 'flyover-settings',
      defaultValue: 'Flyover is off: your device asks for reduced motion',
    }),
    'setting-announce-still': t('setting-announce-still', {
      ns: 'flyover-settings',
      defaultValue: 'Flyover is off: Globe motion is Still',
    }),
    'setting-shortcut': t('setting-shortcut', { ns: 'flyover-settings', defaultValue: 'Flyover on this page' }),
  };
}
