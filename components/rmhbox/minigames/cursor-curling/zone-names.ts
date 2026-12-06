/**
 * The rings' spoken names. Each is a literal call so the extractor sees it (a key built at run time never reaches
 * `locales/en/cursor-curling.json`).
 */
import type { TFunction } from 'i18next';
import type { Zone } from '@/lib/rmhbox/cursor-curling/rules';

export function zoneName(t: TFunction, zone: Zone): string {
  switch (zone) {
    case 'button':
      return t('zone-button', { ns: 'cursor-curling', defaultValue: 'Button' });
    case 'inner':
      return t('zone-inner', { ns: 'cursor-curling', defaultValue: 'Inner ring' });
    case 'outer':
      return t('zone-outer', { ns: 'cursor-curling', defaultValue: 'Outer ring' });
    case 'house':
      return t('zone-house', { ns: 'cursor-curling', defaultValue: 'House' });
    case 'out':
      return t('zone-out', { ns: 'cursor-curling', defaultValue: 'Out of play' });
  }
}
