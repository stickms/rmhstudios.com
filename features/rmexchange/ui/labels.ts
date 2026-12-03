/** Display names for sectors; literal t() keys so the extractor sees each one. */
import type { TFunction } from 'i18next';

export function sectorLabel(t: TFunction, sector: string): string {
  switch (sector) {
    case 'tech':
      return t('sector.tech', { defaultValue: 'Tech' });
    case 'banks':
      return t('sector.banks', { defaultValue: 'Banks' });
    case 'pharma':
      return t('sector.pharma', { defaultValue: 'Pharma' });
    case 'energy':
      return t('sector.energy', { defaultValue: 'Energy' });
    case 'consumer':
      return t('sector.consumer', { defaultValue: 'Consumer' });
    case 'auto':
      return t('sector.auto', { defaultValue: 'Auto' });
    case 'media':
      return t('sector.media', { defaultValue: 'Media' });
    case 'crypto':
      return t('sector.crypto', { defaultValue: 'Crypto' });
    default:
      return sector;
  }
}
