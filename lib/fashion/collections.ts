/**
 * **The collections** — RMH Fashion's four collections and the sixteen looks
 * in them, as checked-in data.
 *
 * A look is nothing but an outfit the studio already understands: a figure
 * (height, build, taper), a tone, and a list of garments from
 * `./garments.ts`, each in one of the wardrobe's dyes. So every look on
 * `/rmh-fashion/collections/$id` can be put on the 3D figure as it stands
 * (`/rmh-fashion/studio?look=<id>`), and the drawn fashion plates on the site
 * are made from the same rows.
 *
 * The words for each collection and look (names, notes, stories) live with the
 * UI in `components/rmhfashion/site/copy.ts`, where they go through `t()`.
 * This file is client-safe and holds no prose, so the routes can validate a
 * param against it without pulling copy into the entry bundle.
 */

import type { FigureSpec } from './figure';
import { defaultOutfit, type Outfit, type WornItem } from './wardrobe';
import type { SwatchId } from './palette';

export type CollectionId = 'galerie-des-glaces' | 'petit-trianon' | 'fetes-de-nuit' | 'orangerie';

export const COLLECTION_IDS: readonly CollectionId[] = [
  'galerie-des-glaces',
  'petit-trianon',
  'fetes-de-nuit',
  'orangerie',
];

export function isCollectionId(value: string): value is CollectionId {
  return (COLLECTION_IDS as readonly string[]).includes(value);
}

export interface Look {
  /** Stable id: the `?look=` value the studio reads. */
  id: string;
  figure: FigureSpec;
  tone: SwatchId;
  worn: WornItem[];
}

export interface Collection {
  id: CollectionId;
  looks: readonly Look[];
}

const w = (garment: string, swatch: SwatchId): WornItem => ({ garment, swatch });

export const COLLECTIONS: readonly Collection[] = [
  {
    id: 'galerie-des-glaces',
    looks: [
      {
        id: 'glaces-01',
        figure: { height: 1.7, build: 0.4, taper: 0.6 },
        tone: 'sand',
        worn: [
          w('blouse', 'bone'),
          w('skirt', 'rose'),
          w('belt', 'ochre'),
          w('dress-shoes', 'bone'),
          w('earrings', 'ochre'),
          w('necklace', 'ochre'),
        ],
      },
      {
        id: 'glaces-02',
        figure: { height: 1.82, build: 0.5, taper: 0.55 },
        tone: 'clay',
        worn: [
          w('shirt', 'bone'),
          w('blazer', 'sky'),
          w('trousers', 'bone'),
          w('dress-shoes', 'ink'),
          w('watch', 'ochre'),
          w('ring', 'ochre'),
        ],
      },
      {
        id: 'glaces-03',
        figure: { height: 1.66, build: 0.45, taper: 0.5 },
        tone: 'bone',
        worn: [w('dress', 'rose'), w('cardigan', 'bone'), w('sandals', 'bone'), w('bracelet', 'ochre'), w('earrings', 'ochre')],
      },
      {
        id: 'glaces-04',
        figure: { height: 1.74, build: 0.5, taper: 0.5 },
        tone: 'ochre',
        worn: [
          w('blouse', 'sky'),
          w('coat', 'bone'),
          w('skirt', 'bone'),
          w('boots', 'ochre'),
          w('gloves', 'bone'),
          w('earrings', 'ochre'),
        ],
      },
    ],
  },
  {
    id: 'petit-trianon',
    looks: [
      {
        id: 'trianon-01',
        figure: { height: 1.68, build: 0.45, taper: 0.45 },
        tone: 'sand',
        worn: [w('dress', 'bone'), w('belt', 'rose'), w('sandals', 'sand'), w('bucket-hat', 'sand'), w('tote-bag', 'moss')],
      },
      {
        id: 'trianon-02',
        figure: { height: 1.8, build: 0.55, taper: 0.5 },
        tone: 'clay',
        worn: [w('shirt', 'bone'), w('gilet', 'moss'), w('trousers', 'sand'), w('boots', 'clay'), w('scarf', 'rose')],
      },
      {
        id: 'trianon-03',
        figure: { height: 1.62, build: 0.4, taper: 0.55 },
        tone: 'bone',
        worn: [
          w('t-shirt', 'bone'),
          w('cardigan', 'rose'),
          w('skirt', 'sand'),
          w('trainers', 'bone'),
          w('headband', 'moss'),
          w('crossbody-bag', 'clay'),
        ],
      },
      {
        id: 'trianon-04',
        figure: { height: 1.77, build: 0.5, taper: 0.5 },
        tone: 'ochre',
        worn: [
          w('polo-shirt', 'sky'),
          w('shorts', 'sand'),
          w('socks', 'bone'),
          w('trainers', 'bone'),
          w('glasses', 'ink'),
          w('backpack', 'moss'),
        ],
      },
    ],
  },
  {
    id: 'fetes-de-nuit',
    looks: [
      {
        id: 'nuit-01',
        figure: { height: 1.72, build: 0.45, taper: 0.6 },
        tone: 'clay',
        worn: [
          w('dress', 'plum'),
          w('coat', 'ink'),
          w('gloves', 'ink'),
          w('dress-shoes', 'ink'),
          w('earrings', 'ochre'),
          w('necklace', 'ochre'),
        ],
      },
      {
        id: 'nuit-02',
        figure: { height: 1.85, build: 0.55, taper: 0.6 },
        tone: 'sand',
        worn: [
          w('shirt', 'bone'),
          w('blazer', 'ink'),
          w('trousers', 'ink'),
          w('dress-shoes', 'ink'),
          w('face-mask', 'plum'),
          w('ring', 'ochre'),
          w('watch', 'ochre'),
        ],
      },
      {
        id: 'nuit-03',
        figure: { height: 1.69, build: 0.4, taper: 0.55 },
        tone: 'ink',
        worn: [w('jumpsuit', 'indigo'), w('belt', 'ochre'), w('bracelet', 'ochre'), w('earrings', 'ochre'), w('dress-shoes', 'ink')],
      },
      {
        id: 'nuit-04',
        figure: { height: 1.75, build: 0.5, taper: 0.5 },
        tone: 'slate',
        worn: [w('blouse', 'plum'), w('raincoat', 'indigo'), w('skirt', 'ink'), w('boots', 'ink'), w('ring', 'ochre')],
      },
    ],
  },
  {
    id: 'orangerie',
    looks: [
      {
        id: 'orangerie-01',
        figure: { height: 1.78, build: 0.55, taper: 0.5 },
        tone: 'bone',
        worn: [
          w('long-sleeve-tee', 'bone'),
          w('jumper', 'ochre'),
          w('parka', 'moss'),
          w('jeans', 'indigo'),
          w('boots', 'clay'),
          w('beanie', 'ochre'),
          w('scarf', 'sand'),
          w('gloves', 'clay'),
        ],
      },
      {
        id: 'orangerie-02',
        figure: { height: 1.7, build: 0.5, taper: 0.45 },
        tone: 'sand',
        worn: [
          w('shirt', 'sand'),
          w('jumper', 'bone'),
          w('coat', 'clay'),
          w('trousers', 'moss'),
          w('dress-shoes', 'clay'),
          w('scarf', 'ochre'),
        ],
      },
      {
        id: 'orangerie-03',
        figure: { height: 1.64, build: 0.4, taper: 0.5 },
        tone: 'clay',
        worn: [w('tank-top', 'bone'), w('jacket', 'ochre'), w('leggings', 'ink'), w('trainers', 'bone'), w('cap', 'moss'), w('chain', 'ochre')],
      },
      {
        id: 'orangerie-04',
        figure: { height: 1.88, build: 0.6, taper: 0.55 },
        tone: 'ochre',
        worn: [
          w('long-sleeve-tee', 'sand'),
          w('gilet', 'ochre'),
          w('joggers', 'moss'),
          w('trainers', 'sand'),
          w('sunglasses', 'ink'),
          w('tote-bag', 'sand'),
        ],
      },
    ],
  },
];

export function getCollection(id: CollectionId): Collection {
  return COLLECTIONS.find((c) => c.id === id)!;
}

/** Every look, in collection order. */
export const ALL_LOOKS: readonly Look[] = COLLECTIONS.flatMap((c) => c.looks);

export function findLook(id: string): { look: Look; collection: CollectionId } | null {
  for (const c of COLLECTIONS) {
    const look = c.looks.find((l) => l.id === id);
    if (look) return { look, collection: c.id };
  }
  return null;
}

/** The studio's starting outfit for a look, or its usual default for an unknown id. */
export function outfitForLook(id: string | undefined): Outfit {
  const found = id ? findLook(id) : null;
  if (!found) return defaultOutfit();
  const { look } = found;
  return { figure: { ...look.figure }, tone: look.tone, worn: look.worn.map((x) => ({ ...x })) };
}
