/**
 * What narrows and orders the backpack, the catalog and the store's pages: their drop-downs, the search box and
 * "Show stock items", with the choices the game's code fills them with (backpack_panel.cpp,
 * charinfo_armory_subpanel.cpp, tf_store_page2.cpp). Pure; tested in listing.test.ts.
 */

import { classBit, TF_CLASSES, type CatalogItem, type Quality } from '@/lib/tf2-loadout/catalog-types';

export interface Listing {
  /** The drop-down that is open, by its panel's name in lower case. */
  drop?: string;
  /** What each drop-down is on, where that is not its first. */
  picks?: Readonly<Record<string, number>>;
  search?: string;
  /** "Show stock items". */
  stock?: boolean;
}

type Words = readonly [token: string, words: string];
type ListKind = 'backpack' | 'armory' | 'store';

const CLASS_FILTERS = ['Scout', 'Sniper', 'Soldier', 'Demoman', 'Medic', 'Heavy', 'Pyro', 'Spy', 'Engineer'] as const;

const SORTS: readonly Words[] = [
  ['Backpack_SortBy_Header', 'Sort Backpack'],
  ['Backpack_SortBy_Rarity', 'Sort by Quality'],
  ['Backpack_SortBy_Type', 'Sort by Type'],
  ['Backpack_SortBy_Class', 'Sort by Class'],
  ['Backpack_SortBy_Slot', 'Sort by Loadout Slot'],
  ['Backpack_SortBy_Date', 'Sort by Date'],
];
const BORDERS: readonly Words[] = [
  ['TF_Backpack_ShowNoBorders', 'No Item Borders'],
  ['TF_Backpack_ShowQualityBorders', 'Show Quality Color Borders'],
  ['TF_Backpack_ShowMarketableBorders', 'Show Marketable Borders Only'],
];
const CATALOG: readonly Words[] = [
  ['ArmoryFilter_AllItems', 'All Items'],
  ['ArmoryFilter_Weapons', 'Weapons'],
  ['ArmoryFilter_MiscItems', 'Cosmetics'],
  ['ArmoryFilter_ActionItems', 'Action Items'],
  ['ArmoryFilter_AllClass', 'All-Class Items'],
  ...CLASS_FILTERS.map((c): Words => [`ArmoryFilter_${c}`, `${c} Items`]),
];
const STORE_SORTS: readonly Words[] = [
  ['Store_SortType_DateNewest', 'Newest First'],
  ['Store_SortType_DateOldest', 'Oldest First'],
  ['Store_SortType_HighestPrice', 'Highest price'],
  ['Store_SortType_LowestPrice', 'Lowest price'],
  ['Store_SortType_Alphabetical', 'Alphabetical'],
];
const STORE_SLOTS: readonly Words[] = [
  ['Store_ClassFilter_None', 'All Items'],
  ['LoadoutSlot_Primary', 'Primary'],
  ['LoadoutSlot_Secondary', 'Secondary'],
  ['LoadoutSlot_Melee', 'Melee'],
];

/** The choices of a drop-down, and the one it starts on. */
const COMBOS: Readonly<Record<ListKind, Readonly<Record<string, { items: readonly Words[]; first?: number }>>>> = {
  backpack: { sortbycombobox: { items: SORTS }, showraritycombobox: { items: BORDERS, first: 1 } },
  armory: { filtercombobox: { items: CATALOG } },
  store: { sortfiltercombobox: { items: STORE_SORTS }, subcategoryfiltercombobox: { items: STORE_SLOTS } },
};

export const combosOf = (kind: ListKind) => Object.keys(COMBOS[kind]);
export const comboItems = (kind: ListKind, name: string): readonly Words[] => COMBOS[kind][name]?.items ?? [];
export const picked = (kind: ListKind, list: Listing, name: string): number => list.picks?.[name] ?? COMBOS[kind][name]?.first ?? 0;
/** The words in the box: "Sort Backpack" is back in its own as soon as the backpack is sorted. */
export const comboWords = (kind: ListKind, list: Listing, name: string): Words =>
  comboItems(kind, name)[name === 'sortbycombobox' ? 0 : picked(kind, list, name)] ?? ['', ''];

/** What a press on one of these controls changes; undefined for any other command. */
export function listingStep(kind: ListKind, list: Listing, command: string): Listing | undefined {
  const [verb = '', name = '', raw = ''] = command.split(' ');
  if (verb === '_search') return { ...list, drop: undefined, search: command.slice(8) };
  if (verb === '_stock') return { ...list, drop: undefined, stock: !list.stock };
  if (verb === '_drop') return { ...list, drop: list.drop === name || !comboItems(kind, name).length ? undefined : name };
  if (verb === '_pick') return { ...list, drop: undefined, picks: { ...list.picks, [name]: Number(raw) || 0 } };
  if (list.drop && command === 'back') return { ...list, drop: undefined };
  return undefined;
}

const matches = (search: string | undefined) => {
  const words = search?.trim().toLowerCase();
  return (i: CatalogItem) => !words || i.n.toLowerCase().includes(words);
};

const QUALITIES: readonly Quality[] = ['unusual', 'collectors', 'decorated', 'strange', 'haunted', 'genuine', 'vintage', 'community', 'selfmade', 'valve', 'unique', 'normal'];
const SLOTS = ['primary', 'secondary', 'melee', 'building', 'pda', 'pda2', 'head', 'misc', 'action', 'taunt'];
const rank = (list: readonly string[], v: string) => (list.indexOf(v) + list.length + 1) % (list.length + 1);

/** An item one owns, in the quality one owns it in. */
export interface Owned {
  item: CatalogItem;
  quality: Quality;
}

/** The backpack as it is ordered and searched. A sort is stable: what it leaves equal stays in the order it was in. */
export function listBackpack(own: readonly Owned[], stock: readonly Owned[], list: Listing): readonly Owned[] {
  const out = (list.stock ? stock : own).filter(({ item }) => matches(list.search)(item));
  const by: Record<number, (a: Owned, b: Owned) => number> = {
    1: (a, b) => rank(QUALITIES, a.quality) - rank(QUALITIES, b.quality),
    2: (a, b) => a.item.t.localeCompare(b.item.t, 'en'),
    3: (a, b) => a.item.c - b.item.c,
    4: (a, b) => rank(SLOTS, a.item.s) - rank(SLOTS, b.item.s),
  };
  const order = by[picked('backpack', list, 'sortbycombobox')];
  return order ? out.sort(order) : out;
}

/** Whether an item's border shows, by "Show Quality Color Borders" and its two others. */
export function borderShows(list: Listing, quality: Quality): boolean {
  const mode = picked('backpack', list, 'showraritycombobox');
  return mode === 1 || (mode === 2 && !['unique', 'normal', 'community', 'selfmade', 'valve'].includes(quality));
}

const ALL_CLASSES = TF_CLASSES.reduce((bits, c) => bits | classBit(c), 0);

/** The catalog's items under its filter. */
export function listCatalog(items: readonly CatalogItem[], list: Listing): readonly CatalogItem[] {
  const pick = picked('armory', list, 'filtercombobox');
  if (!pick) return items;
  if (pick === 1) return items.filter((i) => i.s === 'primary' || i.s === 'secondary' || i.s === 'melee');
  if (pick === 2) return items.filter((i) => i.s === 'head' || i.s === 'misc');
  if (pick === 3) return items.filter((i) => i.s === 'action' || i.s === 'taunt');
  if (pick === 4) return items.filter((i) => i.c === ALL_CLASSES);
  const cls = TF_CLASSES.find((c) => c === CLASS_FILTERS[pick - 5]?.toLowerCase());
  return cls ? items.filter((i) => i.c !== ALL_CLASSES && i.c & classBit(cls)) : items;
}

/** A store page's items: searched, by slot, in the order asked for. The newest have the highest numbers. */
export function listStore(items: readonly CatalogItem[], list: Listing, price: (i: CatalogItem) => number): readonly CatalogItem[] {
  const slot = ['', 'primary', 'secondary', 'melee'][picked('store', list, 'subcategoryfiltercombobox')];
  const out = items.filter((i) => matches(list.search)(i) && (!slot || i.s === slot));
  switch (picked('store', list, 'sortfiltercombobox')) {
    case 1:
      return out.sort((a, b) => a.id - b.id);
    case 2:
      return out.sort((a, b) => price(b) - price(a));
    case 3:
      return out.sort((a, b) => price(a) - price(b));
    case 4:
      return out.sort((a, b) => a.n.localeCompare(b.n, 'en'));
    default:
      return out.sort((a, b) => b.id - a.id);
  }
}
