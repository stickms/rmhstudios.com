/**
 * The words for RMH Fashion's collections and looks, translated. The rows themselves (figures, garments, dyes)
 * are `lib/fashion/collections.ts`; this joins them to their names here so the home page, the collections pages,
 * the lookbook and the studio share one copy of each.
 *
 * Every string is a literal `t()` call: `i18next-cli` reads `defaultValue` literally, so a key computed from a
 * row would extract as an empty string and serve it to every locale.
 */
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { COLLECTIONS, type CollectionId, type Look } from '@/lib/fashion/collections';

export interface CollectionCopy {
  name: string;
  season: string;
  /** One line in script under the name. */
  motto: string;
  /** Two sentences for cards and the head of the page. */
  lede: string;
  /** The collection's story, in paragraphs. */
  story: string[];
}

export interface LookCopy {
  name: string;
  note: string;
}

function collectionCopy(t: TFunction, id: CollectionId): CollectionCopy {
  switch (id) {
    case 'galerie-des-glaces':
      return {
        name: t('col.glaces.name', { defaultValue: 'Galerie des Glaces' }),
        season: t('col.glaces.season', { defaultValue: 'Spring–Summer' }),
        motto: t('col.glaces.motto', { defaultValue: 'Seventeen arches, each one a mirror' }),
        lede: t('col.glaces.lede', {
          defaultValue:
            'Four looks cut for the Hall of Mirrors: pale silk, blush, sky and gilt, made to be seen twice. Every surface is a thin one, so the reflection does the layering.',
        }),
        story: [
          t('col.glaces.story-1', {
            defaultValue:
              'The Hall of Mirrors at Versailles is 73 metres long. Its seventeen arcaded windows face seventeen arches of mirror, 357 panes in all, set there between 1678 and 1684 so that the garden came indoors and everyone in the room saw themselves arrive.',
          }),
          t('col.glaces.story-2', {
            defaultValue:
              'A room like that punishes bulk. So this collection stays close to the body: blouses at 15 millimetres, a skirt at 20, a single coat at 46 for the last look, and the rest is gilt worn at the ear, the throat and the wrist, where a mirror catches it.',
          }),
        ],
      };
    case 'petit-trianon':
      return {
        name: t('col.trianon.name', { defaultValue: 'Petit Trianon' }),
        season: t('col.trianon.season', { defaultValue: 'Resort' }),
        motto: t('col.trianon.motto', { defaultValue: 'Linen for the queen’s hamlet' }),
        lede: t('col.trianon.lede', {
          defaultValue:
            'The pastoral collection: undyed bone, sand and moss, a rose ribbon, flat shoes for gravel. Four looks for walking out of the palace and into the garden.',
        }),
        story: [
          t('col.trianon.story-1', {
            defaultValue:
              'In 1783 Élisabeth Vigée Le Brun showed Marie Antoinette at the Salon in a plain white muslin gown, the chemise à la reine. The portrait was withdrawn within days: the court read a queen in an undergarment. Within a few seasons half of Paris was wearing one.',
          }),
          t('col.trianon.story-2', {
            defaultValue:
              'That same year work began on the Hameau de la Reine, a model farm beside the Petit Trianon with a dairy, a mill and a belvedere over the lake. The looks borrow its plainness: a bone dress with a rose belt, a moss gilet over a shirt, a cardigan in powdered rose, a sky polo and shorts for the belvedere.',
          }),
        ],
      };
    case 'fetes-de-nuit':
      return {
        name: t('col.nuit.name', { defaultValue: 'Fêtes de nuit' }),
        season: t('col.nuit.season', { defaultValue: 'Autumn–Winter' }),
        motto: t('col.nuit.motto', { defaultValue: 'Lit by fireworks over the Grand Canal' }),
        lede: t('col.nuit.lede-light', {
          defaultValue:
            'The night collection: plum, ink and indigo with a rose point of light for every firework. A masquerade, a firework display and a walk along the canal in the rain.',
        }),
        story: [
          t('col.nuit.story-1', {
            defaultValue:
              'Versailles kept its grandest parties for the dark. The Grand Canal, 1,670 metres long, carried gondolas sent from Venice, and the fêtes ended in fireworks reflected in the water and in the windows of the palace.',
          }),
          t('col.nuit.story-2', {
            defaultValue:
              'Dark cloth swallows detail, so this collection draws with gold instead: earrings, a necklace, a ring, a belt buckle, set against plum and ink. The masquerade look is the only one with a face mask, and it is dyed to match the night.',
          }),
        ],
      };
    case 'orangerie':
      return {
        name: t('col.orangerie.name', { defaultValue: 'Orangerie' }),
        season: t('col.orangerie.season', { defaultValue: 'Winter' }),
        motto: t('col.orangerie.motto', { defaultValue: 'Warm enough to winter an orange tree' }),
        lede: t('col.orangerie.lede', {
          defaultValue:
            'The heaviest collection we make: ochre, clay, moss and sand, layered up to 55 millimetres off the skin. Four looks for the cold months, named for the glasshouse where the orange trees wait out the frost.',
        }),
        story: [
          t('col.orangerie.story-1', {
            defaultValue:
              'Jules Hardouin-Mansart built the Orangerie below the south parterre between 1684 and 1686. Its walls are up to five metres thick and its windows face south, so the orange, lemon and palm trees carried in each October in their wooden caisses never freeze.',
          }),
          t('col.orangerie.story-2', {
            defaultValue:
              'Layering is how we keep warm, and in this studio layering is a distance, not a stacking order: a 12 millimetre tee, a 26 millimetre jumper, a 55 millimetre parka. The first look wears eight pieces at once and the figure still turns.',
          }),
        ],
      };
  }
}

function lookCopy(t: TFunction, id: string): LookCopy {
  switch (id) {
    case 'glaces-01':
      return {
        name: t('look.glaces-01.name', { defaultValue: 'Le Grand Couvert' }),
        note: t('look.glaces-01.note', {
          defaultValue: 'A bone blouse over a powdered-rose skirt, gilt at the waist, the ears and the throat.',
        }),
      };
    case 'glaces-02':
      return {
        name: t('look.glaces-02.name', { defaultValue: 'L’Œil-de-bœuf' }),
        note: t('look.glaces-02.note', {
          defaultValue: 'A sky blazer at 38 millimetres over a bone shirt and trousers, with a gold watch and ring.',
        }),
      };
    case 'glaces-03':
      return {
        name: t('look.glaces-03.name', { defaultValue: 'Salon de la Paix' }),
        note: t('look.glaces-03.note', {
          defaultValue: 'A rose dress that claims both the body and the legs, a bone cardigan thrown over it, sandals.',
        }),
      };
    case 'glaces-04':
      return {
        name: t('look.glaces-04.name', { defaultValue: 'Dix-sept arcades' }),
        note: t('look.glaces-04.note', {
          defaultValue: 'A bone coat to the knee over a sky blouse, bone gloves and ochre boots: the collection’s one heavy piece.',
        }),
      };
    case 'trianon-01':
      return {
        name: t('look.trianon-01.name', { defaultValue: 'Chemise à la reine' }),
        note: t('look.trianon-01.note', {
          defaultValue: 'The undyed dress of the 1783 portrait, belted in rose, with a sand bucket hat and a moss tote.',
        }),
      };
    case 'trianon-02':
      return {
        name: t('look.trianon-02.name', { defaultValue: 'Le Moulin' }),
        note: t('look.trianon-02.note', {
          defaultValue: 'A moss gilet over a bone shirt, sand trousers, clay boots and a rose scarf at the neck.',
        }),
      };
    case 'trianon-03':
      return {
        name: t('look.trianon-03.name', { defaultValue: 'La Laiterie' }),
        note: t('look.trianon-03.note', {
          defaultValue: 'A powdered-rose cardigan over a bone tee, a sand skirt, a moss headband and a clay crossbody bag.',
        }),
      };
    case 'trianon-04':
      return {
        name: t('look.trianon-04.name', { defaultValue: 'Le Belvédère' }),
        note: t('look.trianon-04.note', {
          defaultValue: 'A sky polo and sand shorts for the walk round the lake, with a moss backpack and reading glasses.',
        }),
      };
    case 'nuit-01':
      return {
        name: t('look.nuit-01.name', { defaultValue: 'Feu d’artifice' }),
        note: t('look.nuit-01.note', {
          defaultValue: 'A plum dress under an ink coat, ink gloves, and gold at the ears and the throat to catch the light.',
        }),
      };
    case 'nuit-02':
      return {
        name: t('look.nuit-02.name', { defaultValue: 'Bal masqué' }),
        note: t('look.nuit-02.note', {
          defaultValue: 'An ink blazer and trousers over a bone shirt, a plum face mask, a gold ring and watch.',
        }),
      };
    case 'nuit-03':
      return {
        name: t('look.nuit-03.name', { defaultValue: 'Illuminations' }),
        note: t('look.nuit-03.note', {
          defaultValue: 'An indigo jumpsuit, one piece from shoulder to ankle, belted in ochre with gold at the wrist.',
        }),
      };
    case 'nuit-04':
      return {
        name: t('look.nuit-04.name', { defaultValue: 'Grand Canal' }),
        note: t('look.nuit-04.note', {
          defaultValue: 'An indigo raincoat at 50 millimetres over a plum blouse and an ink skirt, with ink boots.',
        }),
      };
    case 'orangerie-01':
      return {
        name: t('look.orangerie-01.name', { defaultValue: 'Mille orangers' }),
        note: t('look.orangerie-01.note', {
          defaultValue: 'Eight pieces at once: tee, ochre jumper, moss parka, jeans, clay boots, an ochre beanie, a scarf and gloves.',
        }),
      };
    case 'orangerie-02':
      return {
        name: t('look.orangerie-02.name', { defaultValue: 'Caisse de Versailles' }),
        note: t('look.orangerie-02.note', {
          defaultValue: 'A clay coat over a bone jumper and a sand shirt, moss trousers and an ochre scarf.',
        }),
      };
    case 'orangerie-03':
      return {
        name: t('look.orangerie-03.name', { defaultValue: 'Serre chaude' }),
        note: t('look.orangerie-03.note', {
          defaultValue: 'An ochre jacket over a bone tank, ink leggings, a moss cap and a gold chain: dressed for the glasshouse.',
        }),
      };
    case 'orangerie-04':
      return {
        name: t('look.orangerie-04.name', { defaultValue: 'Le Parterre du Midi' }),
        note: t('look.orangerie-04.note', {
          defaultValue: 'An ochre gilet over a sand long-sleeve, moss joggers and dark glasses for the low winter sun.',
        }),
      };
    default:
      return { name: id, note: '' };
  }
}

export interface CollectionWithCopy {
  id: CollectionId;
  copy: CollectionCopy;
  looks: Array<{ look: Look; copy: LookCopy; index: number }>;
}

/** Every collection with its words and its looks' words, in order. */
export function useCollections(): CollectionWithCopy[] {
  const { t } = useTranslation('c-rmhfashion');
  return COLLECTIONS.map((c) => ({
    id: c.id,
    copy: collectionCopy(t, c.id),
    looks: c.looks.map((look, index) => ({ look, copy: lookCopy(t, look.id), index })),
  }));
}

export function useCollection(id: CollectionId): CollectionWithCopy {
  return useCollections().find((c) => c.id === id)!;
}
