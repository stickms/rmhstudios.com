/**
 * The reader's theme and surroundings names, translated. Literal calls, so `pnpm i18n:extract` sees them, and a
 * `Record` each, so a new one is a type error until it is named.
 */
import type { TFunction } from 'i18next';
import type { Around, ReaderThemeId } from '@/lib/library/reader-look';

export function readerThemeLabels(t: TFunction): Record<ReaderThemeId | 'custom', string> {
  return {
    original: t('look-original', { ns: 'c-library', defaultValue: 'Original' }),
    cream: t('look-cream', { ns: 'c-library', defaultValue: 'Cream' }),
    sepia: t('look-sepia', { ns: 'c-library', defaultValue: 'Sepia' }),
    nature: t('look-nature', { ns: 'c-library', defaultValue: 'Nature' }),
    rose: t('look-rose', { ns: 'c-library', defaultValue: 'Rose' }),
    mist: t('look-mist', { ns: 'c-library', defaultValue: 'Mist' }),
    dusk: t('look-dusk', { ns: 'c-library', defaultValue: 'Dusk' }),
    forest: t('look-forest', { ns: 'c-library', defaultValue: 'Forest' }),
    dark: t('look-dark', { ns: 'c-library', defaultValue: 'Dark' }),
    black: t('look-black', { ns: 'c-library', defaultValue: 'Black' }),
    custom: t('look-custom', { ns: 'c-library', defaultValue: 'Your own' }),
  };
}

export function aroundLabels(t: TFunction): Record<Around, string> {
  return {
    site: t('around-site', { ns: 'c-library', defaultValue: 'Site theme' }),
    page: t('around-page', { ns: 'c-library', defaultValue: 'Page color' }),
    average: t('around-average', { ns: 'c-library', defaultValue: 'Average of the pages' }),
    blur: t('around-blur', { ns: 'c-library', defaultValue: 'Blurred pages' }),
    custom: t('around-custom', { ns: 'c-library', defaultValue: 'Your own color' }),
  };
}
