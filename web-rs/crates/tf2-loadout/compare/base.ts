/** What the comparisons share: dice, made-up catalogs and numbers that two machines round alike. */
import { buildCatalog } from '@/lib/tf2-loadout/catalog-build';
import {
  ITEM_SLOTS,
  QUALITIES,
  RARITIES,
  TF_CLASSES,
  type Catalog,
  type CatalogItem,
  type LoadoutEntry,
  type LoadoutSlots,
} from '@/lib/tf2-loadout/catalog-types';
import { STOCK_ITEMS } from '@/lib/tf2-loadout/rules';

export const short = (v: number) => Math.round(v * 1e4) / 1e4;

/** mulberry32. */
export function dice(seed: number) {
  let s = seed | 0;
  const next = () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const upTo = (n: number) => Math.floor(next() * n);
  return {
    next,
    upTo,
    pick: <T>(list: readonly T[]): T => list[upTo(list.length)]!,
    /** Whether something with this chance happens. */
    odds: (chance: number) => next() < chance,
    /** With few decimals, for what is asked is kept. */
    range: (a: number, b: number) => short(a + (b - a) * next()),
  };
}
export type Dice = ReturnType<typeof dice>;

/**
 * Four decimals, and fewer of a big number, whose last bits add up differently on two machines. The odd part keeps round
 * numbers away from the edge that a last bit would push them over.
 */
export function near(v: number): number | null {
  if (!Number.isFinite(v)) return null;
  let scale = 1e4;
  while (Math.abs(v) * scale > 1e8) scale /= 10;
  return Math.floor(v * scale + 0.3719);
}

const REGIONS = ['hat', 'whole_head', 'face', 'glasses', 'feet', 'back', 'left_shoulder'];
const NAMES = [
  'Red',
  'Team',
  'Ghastly',
  'Gibus',
  'Scatter',
  'Gun',
  'Pyro',
  'Hat',
  'Of-Doom',
  'Wrench',
  'Élite',
  'X_ray',
  'Spooky',
  'Dog',
];
const WEAPON_KEYS = ['scattergun', 'pistol', 'sniperrifle', 'wrench'];

/** Two of these are what `catalog-build.ts` makes, so that its own shape is among the made-up ones. */
const BUILT = `"items_game" {
  "equip_conflicts" { "whole_head" { "hat" "1" "glasses" "1" } }
  "prefabs" {
    "valve" { "item_quality" "unique" }
    "weapon_base" { "prefab" "valve" "item_class" "tf_weapon" "item_slot" "primary" "item_type_name" "#T_Gun" }
    "base_hat" { "item_class" "tf_wearable" "item_slot" "head" "item_type_name" "#T_Hat" "capabilities" { "paintable" "1" } }
    "paint_can" { "attributes" { } }
  }
  "items" {
    "13" { "name" "Scattergun" "prefab" "weapon_base" "item_name" "#T_13" "used_by_classes" { "scout" "1" "engineer" "primary" } }
    "9" { "name" "Shotgun" "prefab" "weapon_base" "item_name" "#T_9" "used_by_classes" { "soldier" "secondary" "engineer" "primary" } }
    "940" { "name" "Gibus" "prefab" "base_hat" "item_name" "#T_940" "equip_region" "hat" "used_by_classes" { "scout" "1" "spy" "1" } }
    "941" { "name" "Visor" "prefab" "base_hat" "item_name" "#T_941" "equip_region" "whole_head" "used_by_classes" { "scout" "1" } }
    "5030" { "name" "Paint Can 4" "prefab" "paint_can" "item_name" "#T_5030" "attributes" { "set item tint RGB" { "value" "14204632" } } }
  }
  "attribute_controlled_attached_particles" { "cosmetic_unusual_effects" { "13" { "system" "a" } "14" { "system" "b" } } }
}`;
const ENGLISH = `"lang" { "Language" "English" "Tokens" { "T_Gun" "Weapon" "T_Hat" "Hat" "T_13" "Scattergun" "T_9" "Shotgun"
  "T_940" "Ghostly Gibus" "T_941" "Visor" "T_5030" "Team Spirit" "Attrib_Particle13" "Burning Flames" "Attrib_Particle14" "Orbit" } }`;

export function catalogOf(d: Dice): Catalog {
  if (d.odds(0.1)) return buildCatalog({ itemsGame: BUILT, english: ENGLISH, label: 'built', now: new Date(0) });
  const some = <T>(list: readonly T[], chance: number) => list.filter(() => d.odds(chance));
  const item = (id: number): CatalogItem => {
    const slot = d.odds(0.45) ? d.pick(['head', 'misc'] as const) : d.pick(ITEM_SLOTS);
    const weapon = slot === 'primary' || slot === 'secondary' || slot === 'melee';
    const groups = () => ({
      [d.pick(['hat', 'headphones', 'shoes'])]: d.upTo(3),
      ...(d.odds(0.3) ? { hat: d.upTo(4) } : {}),
    });
    const usual = Object.values(STOCK_ITEMS).findIndex((ids) => ids.includes(id));
    return {
      id,
      n: some(NAMES, 0.2).join(' ') || 'Thing',
      t: 'Item',
      q: d.pick(QUALITIES),
      s: slot,
      c: d.odds(0.3) ? 511 : d.upTo(512) | (usual >= 0 ? 1 << usual : 0),
      ...(d.odds(0.2)
        ? { o: { [d.pick(TF_CLASSES)]: d.pick(ITEM_SLOTS), [d.pick(TF_CLASSES)]: d.pick(ITEM_SLOTS) } }
        : {}),
      ...(d.odds(0.6) ? { r: some(REGIONS, 0.25) } : {}),
      ...(d.odds(0.5) ? { p: 1 as const } : {}),
      ...(weapon && d.odds(0.2) ? { as: d.pick(['primary', 'secondary', 'melee'] as const) } : {}),
      ...(slot === 'taunt' && d.odds(0.5) ? { tw: d.pick(['primary', 'secondary', 'melee'] as const) } : {}),
      ...(d.odds(0.5) ? { i: d.pick(['a/b.png', 'https://x.test/i.png', 'http://y.test/i.png', '']) } : {}),
      ...(d.odds(0.3)
        ? { st: [0, 1, 2].map((k) => ({ k, n: `Style ${k}`, ...(d.odds(0.5) ? { bg: groups() } : {}) })) }
        : {}),
      ...(d.odds(0.3) ? { bg: groups() } : {}),
      ...(weapon && d.odds(0.6) ? { wk: d.pick(WEAPON_KEYS) } : {}),
      ...(weapon && d.odds(0.6) ? { ps: 'scattergun' } : {}),
      ...(d.odds(0.3) ? { rt: d.pick(RARITIES) } : {}),
      ...(weapon && d.odds(0.4) ? { fz: 1 as const } : {}),
      ...(weapon && d.odds(0.2) ? { sk: { kit: d.pick([5, 6, 7]), base: 13 } } : {}),
      ...(d.odds(0.1)
        ? {
            hr: 1 as const,
            ic: 'tf_weapon',
            at: [
              ['a', 1, 0],
              ['b', 'x', 4],
            ] as CatalogItem['at'],
          }
        : {}),
    };
  };
  const stock = [...new Set(Object.values(STOCK_ITEMS).flat())].filter(() => d.odds(0.25));
  const ids = [...stock, ...Array.from({ length: 4 + d.upTo(16) }, () => 100 + d.upTo(30))];
  return {
    v: 1,
    source: { label: 'dice', hash: 'x', builtAt: '2026-01-01', hasIcons: false },
    items: ids.map(item),
    paints: [
      { id: 7, n: 'Pink', rgb: '#ff69b4' },
      { id: 8, n: 'Two', rgb: '#b8383b', rgb2: '#5885a2' },
    ],
    effects: [11, 12, 13, 14, 15].map((id) => ({
      id,
      n: `Effect ${id}`,
      category: d.odds(0.1) ? (undefined as never) : d.pick(['cosmetic', 'taunt', 'weapon'] as const),
    })),
    ...(d.odds(0.9)
      ? {
          kits: [5, 6].map((id) => ({
            id,
            n: `Kit ${id}`,
            w: Object.fromEntries(some(WEAPON_KEYS, 0.6).map((k) => [k, d.odds(0.95) ? `${k}_${id}` : ''])),
          })),
        }
      : {}),
    conflicts: {
      whole_head: ['hat', 'face', 'glasses'],
      hat: ['whole_head'],
      face: ['whole_head'],
      glasses: d.odds(0.5) ? ['whole_head'] : [],
    },
  };
}

/** A loadout that is right as often as it is wrong. */
export function slotsOf(d: Dice, catalog: Catalog): LoadoutSlots {
  const keys = [
    'primary',
    'secondary',
    'melee',
    'building',
    'pda2',
    'action',
    'cosmetic1',
    'cosmetic2',
    'cosmetic3',
    'cosmetic4',
    'cosmetic11',
    'taunt1',
    'taunt3',
  ];
  const out: LoadoutSlots = {};
  for (let i = d.upTo(9); i >= 0; i--) out[d.pick(keys)] = entryOf(d, catalog);
  return out;
}

export function entryOf(d: Dice, catalog: Catalog): LoadoutEntry {
  const maybe = <K extends string, T>(key: K, chance: number, value: () => T) =>
    d.odds(chance) ? { [key]: value() } : {};
  return {
    item: d.odds(0.05) ? 99999 : d.pick(catalog.items).id,
    ...maybe('paint', 0.3, () => d.pick([7, 8, 9])),
    ...maybe('effect', 0.3, () => d.pick([11, 12, 13, 14, 15, 16])),
    ...maybe('fx', 0.2, () => ({
      ...maybe('x', 0.5, () => d.range(-3, 3)),
      ...maybe('s', 0.5, () => d.range(0, 6)),
      ...maybe('z', 0.2, () => d.range(-1, 1)),
    })),
    ...maybe('style', 0.2, () => d.upTo(4)),
    ...maybe('kit', 0.2, () => d.pick([5, 6, 7])),
    ...maybe('wear', 0.2, () => 1 + d.upTo(5)),
    ...maybe('seed', 0.2, () => d.upTo(1e9)),
    ...maybe('festive', 0.2, () => d.odds(0.7)),
    ...maybe('sheen', 0.2, () => d.upTo(9)),
    ...maybe('streaker', 0.15, () => 2000 + d.upTo(10)),
  } as LoadoutEntry;
}
