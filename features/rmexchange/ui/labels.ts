/** Display names for sectors; literal t() keys so the extractor sees each one. */
import type { TFunction } from 'i18next';

export function sectorLabel(t: TFunction, sector: string): string {
  switch (sector) {
    case 'tech':
      return t('sector.tech', { ns: 'rmexchange', defaultValue: 'Tech' });
    case 'banks':
      return t('sector.banks', { ns: 'rmexchange', defaultValue: 'Banks' });
    case 'pharma':
      return t('sector.pharma', { ns: 'rmexchange', defaultValue: 'Pharma' });
    case 'energy':
      return t('sector.energy', { ns: 'rmexchange', defaultValue: 'Energy' });
    case 'consumer':
      return t('sector.consumer', { ns: 'rmexchange', defaultValue: 'Consumer' });
    case 'auto':
      return t('sector.auto', { ns: 'rmexchange', defaultValue: 'Auto' });
    case 'media':
      return t('sector.media', { ns: 'rmexchange', defaultValue: 'Media' });
    case 'crypto':
      return t('sector.crypto', { ns: 'rmexchange', defaultValue: 'Crypto' });
    default:
      return sector;
  }
}
