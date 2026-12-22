import { describe, expect, it } from 'vitest';
import type { CatalogItem } from '@/lib/tf2-loadout/catalog-types';
import { borderShows, comboWords, listBackpack, listCatalog, listingStep, listStore, type Listing, type Owned } from './listing';

const item = (id: number, n: string, over: Partial<CatalogItem> = {}): CatalogItem => ({ id, n, t: 'Weapon', q: 'unique', s: 'primary', c: 1, ...over });
const own: Owned[] = [
  { item: item(1, 'Zapper', { s: 'melee', t: 'Wrench' }), quality: 'unique' },
  { item: item(2, 'Beret', { s: 'head', t: 'Hat', c: 511 }), quality: 'unusual' },
  { item: item(3, 'Axe', { t: 'Axe' }), quality: 'strange' },
];
const names = (list: readonly (Owned | CatalogItem)[]) => list.map((i) => ('item' in i ? i.item.n : i.n));
const pick = (name: string, i: number, list: Listing = {}) => listingStep('backpack', list, `_pick ${name} ${i}`)!;

describe('the lists of items', () => {
  it('a drop-down opens, takes a choice and shuts', () => {
    const open = listingStep('backpack', {}, '_drop sortbycombobox')!;
    expect(open.drop).toBe('sortbycombobox');
    expect(listingStep('backpack', open, '_drop sortbycombobox')!.drop).toBeUndefined();
    expect(listingStep('backpack', open, 'back')!.drop).toBeUndefined();
    expect(pick('sortbycombobox', 1, open)).toEqual({ drop: undefined, picks: { sortbycombobox: 1 } });
    expect(listingStep('backpack', {}, 'back')).toBeUndefined();
    expect(listingStep('armory', {}, '_drop sortbycombobox')!.drop).toBeUndefined();
  });

  it('sorts and searches the backpack, whose sort box goes back to its header', () => {
    expect(names(listBackpack(own, [], {}))).toEqual(['Zapper', 'Beret', 'Axe']);
    const sorted = pick('sortbycombobox', 1);
    expect(names(listBackpack(own, [], sorted))).toEqual(['Beret', 'Axe', 'Zapper']);
    expect(comboWords('backpack', sorted, 'sortbycombobox')[1]).toBe('Sort Backpack');
    expect(names(listBackpack(own, [], pick('sortbycombobox', 4)))).toEqual(['Axe', 'Zapper', 'Beret']);
    expect(names(listBackpack(own, [], listingStep('backpack', {}, '_search a P')!))).toEqual([]);
    expect(names(listBackpack(own, [], listingStep('backpack', {}, '_search APP')!))).toEqual(['Zapper']);
    expect(names(listBackpack(own, own.slice(2), listingStep('backpack', {}, '_stock')!))).toEqual(['Axe']);
  });

  it('colours the borders asked for', () => {
    const shown = (list: Listing) => (['unique', 'strange'] as const).map((q) => borderShows(list, q));
    expect(shown({})).toEqual([true, true]);
    expect(shown(pick('showraritycombobox', 0))).toEqual([false, false]);
    expect(shown(pick('showraritycombobox', 2))).toEqual([false, true]);
  });

  it('filters the catalog and orders the store', () => {
    const items = own.map((o) => o.item);
    const filter = (i: number) => names(listCatalog(items, listingStep('armory', {}, `_pick filtercombobox ${i}`)!));
    expect([filter(0), filter(1), filter(2), filter(4), filter(5)]).toEqual([['Zapper', 'Beret', 'Axe'], ['Zapper', 'Axe'], ['Beret'], ['Beret'], ['Zapper', 'Axe']]);
    const store = (command: string) => names(listStore(items, listingStep('store', {}, command)!, (i) => i.id));
    expect(store('_pick sortfiltercombobox 0')).toEqual(['Axe', 'Beret', 'Zapper']);
    expect(store('_pick sortfiltercombobox 3')).toEqual(['Zapper', 'Beret', 'Axe']);
    expect(store('_pick sortfiltercombobox 4')).toEqual(['Axe', 'Beret', 'Zapper']);
    expect(store('_pick subcategoryfiltercombobox 3')).toEqual(['Zapper']);
  });
});
