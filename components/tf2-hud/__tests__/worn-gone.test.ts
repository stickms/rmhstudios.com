import { expect, it } from 'vitest';
import type { CatalogIndex } from '@/lib/tf2-loadout/use-catalog';
import { wornItems } from '../loadout/worn';

it('a cosmetic that is gone from the catalog is worn without an effect', () => {
  const none = () => undefined;
  const idx = {
    catalog: { items: [] },
    item: none,
    paint: none,
    effect: () => ({ id: 3 }),
    kit: none,
  } as unknown as CatalogIndex;
  const worn = wornItems(idx, 'scout', { cosmetic1: { item: 9, effect: 3 } }, ['cosmetic1']);
  expect(worn).toMatchObject([{ slotKey: 'cosmetic1', itemId: 9, effect: undefined }]);
});
