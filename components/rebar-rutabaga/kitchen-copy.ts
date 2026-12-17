/**
 * The kitchen page's new words (the maximalist redesign, "Kitchen"), as literal `t()` calls so the extractor sees
 * them: the house story of each supplier, the tool and note of each station, and the caption of every picture.
 * Supplier stories and station notes are house facts (invented, internal to the restaurant, consistent with copy.ts and
 * producers.ts); captions and the market facts are outside facts, sourced in `sources/kitchen.md`.
 */
import type { TFunction } from 'i18next';
import type { Producer } from '@/lib/rebar-rutabaga/producers';

/** A supplier's house story. */
export function supplierStory(id: Producer['id'], t: TFunction): string {
  switch (id) {
    case 'birch':
      return t('c-rebar-rutabaga:kitchen.max.storyBirch', {
        defaultValue: 'The owner of the stand is paid in syrup, one litre for every eleven days of tapping, delivered in May.',
      });
    case 'oyster':
      return t('c-rebar-rutabaga:kitchen.max.storyOyster', {
        defaultValue: 'Lifted by a diver who will not go down once the water is warmer than twelve degrees, so the oyster leaves the menu with him.',
      });
    case 'swede':
      return t('c-rebar-rutabaga:kitchen.max.storySwede', {
        defaultValue: 'One field, one variety. The farmer posts a photograph of the field on the first of every month; they hang on the door of the walk-in.',
      });
    case 'cod':
      return t('c-rebar-rutabaga:kitchen.max.storyCod', {
        defaultValue: 'The collar is the part the fishmonger keeps for himself. He sold us his only after the kitchen cooked him one.',
      });
    case 'marrow':
      return t('c-rebar-rutabaga:kitchen.max.storyMarrow', {
        defaultValue: 'The butcher saws every bone to nine centimetres so it fits the roasting tray, and has never asked why.',
      });
    case 'lingon':
      return t('c-rebar-rutabaga:kitchen.max.storyLingon', {
        defaultValue: 'The same three pickers every September since 2021, paid by the kilo and in one dinner each.',
      });
    case 'reindeer':
      return t('c-rebar-rutabaga:kitchen.max.storyReindeer', {
        defaultValue: 'The family eats here once a year and asks for the smoke sphere to be broken by the youngest at the table.',
      });
    case 'cloud':
      return t('c-rebar-rutabaga:kitchen.max.storyCloud', {
        defaultValue: 'The berries arrive frozen, in a cool box marked only with a drawing of a cloud. We have never seen the bog.',
      });
    case 'rye':
      return t('c-rebar-rutabaga:kitchen.max.storyRye', {
        defaultValue: 'The miller sends a sack of the first grind of every harvest, and a note of what the stones sounded like.',
      });
    case 'beer':
      return t('c-rebar-rutabaga:kitchen.max.storyBeer', {
        defaultValue: 'The pilsner for course two and the black malt in the gravel both come from here. The brewers taste the gravel with every new batch.',
      });
    case 'coffee':
      return t('c-rebar-rutabaga:kitchen.max.storyCoffee', {
        defaultValue: 'Roasted Mondays. The roaster delivers by bicycle: four kilometres, eleven minutes, one hill.',
      });
  }
}

export type ToolId = 'bell' | 'knife' | 'spoon' | 'oyster' | 'whisk' | 'spike';

/** A station's tool and the house note on it, in the stations' order. */
export function stationTools(t: TFunction): { id: ToolId; name: string; note: string }[] {
  return [
    {
      id: 'bell',
      name: t('c-rebar-rutabaga:kitchen.max.toolBell', { defaultValue: 'Call bell' }),
      note: t('c-rebar-rutabaga:kitchen.max.toolBellNote', { defaultValue: 'Rung once as each docket leaves, nine times a seating, eighteen a night.' }),
    },
    {
      id: 'knife',
      name: t('c-rebar-rutabaga:kitchen.max.toolKnife', { defaultValue: 'Cook’s knife' }),
      note: t('c-rebar-rutabaga:kitchen.max.toolKnifeNote', { defaultValue: 'Each sous chef keeps two. On Fridays they swap stations, never knives.' }),
    },
    {
      id: 'spoon',
      name: t('c-rebar-rutabaga:kitchen.max.toolSpoon', { defaultValue: 'Slotted spoon' }),
      note: t('c-rebar-rutabaga:kitchen.max.toolSpoonNote', {
        defaultValue: 'The only thing that lifts a sphere out of the bath. A ladle would carry the calcium with it and the skin would keep setting.',
      }),
    },
    {
      id: 'oyster',
      name: t('c-rebar-rutabaga:kitchen.max.toolOyster', { defaultValue: 'Oyster knife' }),
      note: t('c-rebar-rutabaga:kitchen.max.toolOysterNote', { defaultValue: 'Short and stiff. Twenty-two oysters a seating, one for each chair.' }),
    },
    {
      id: 'whisk',
      name: t('c-rebar-rutabaga:kitchen.max.toolWhisk', { defaultValue: 'Balloon whisk' }),
      note: t('c-rebar-rutabaga:kitchen.max.toolWhiskNote', {
        defaultValue: 'For the alginate, which lumps if it goes into the cloudberry all at once. The butter is churned by machine.',
      }),
    },
    {
      id: 'spike',
      name: t('c-rebar-rutabaga:kitchen.max.toolSpike', { defaultValue: 'Docket spike' }),
      note: t('c-rebar-rutabaga:kitchen.max.toolSpikeNote', { defaultValue: 'Every docket ends here once its plate has gone. Eighteen a night, counted at close.' }),
    },
  ];
}

export type KitchenPic =
  | 'heda'
  | 'lobster'
  | 'kalf'
  | 'asparagus'
  | 'turkeypie'
  | 'bluebell'
  | 'yesbay'
  | 'nordkyn'
  | 'labeler'
  | 'locomotive'
  | 'semaphore'
  | 'munkedal'
  | 'modelboard'
  | 'radish'
  | 'eggplant'
  | 'tomato'
  | 'chou'
  | 'citron'
  | 'vendor'
  | 'cuneiform';

/** What each picture is. Outside facts: sources/kitchen.md. */
export function kitchenCaptions(t: TFunction): Record<KitchenPic, string> {
  return {
    heda: t('c-rebar-rutabaga:kitchen.max.capHeda', { defaultValue: 'Willem Claesz Heda, Still Life with Oysters, a Silver Tazza, and Glassware, 1635. The Met.' }),
    lobster: t('c-rebar-rutabaga:kitchen.max.capLobster', { defaultValue: 'Abraham van Beyeren, Still Life with Lobster and Fruit, probably early 1650s. The Met.' }),
    kalf: t('c-rebar-rutabaga:kitchen.max.capKalf', { defaultValue: 'Willem Kalf, Still Life with Fruit, Glassware, and a Wanli Bowl, 1659. The Met.' }),
    asparagus: t('c-rebar-rutabaga:kitchen.max.capAsparagus', { defaultValue: 'Adriaen Coorte, Still Life with Asparagus, 1697. Rijksmuseum.' }),
    turkeypie: t('c-rebar-rutabaga:kitchen.max.capTurkeypie', { defaultValue: 'Pieter Claesz, Still Life with a Turkey Pie, 1627. Rijksmuseum.' }),
    bluebell: t('c-rebar-rutabaga:kitchen.max.capBluebell', {
      defaultValue: 'A lithographed salmon can, printed on the tin instead of a paper label. American Can Company advertisement, 1918.',
    }),
    yesbay: t('c-rebar-rutabaga:kitchen.max.capYesbay', { defaultValue: 'Sea Lion brand red salmon, label of the Yes Bay Canning Co., Alaska.' }),
    nordkyn: t('c-rebar-rutabaga:kitchen.max.capNordkyn', { defaultValue: 'Nordkyn Sardines, canned smoked sardines of the Bergen Canning Co., trademark registered 20 August 1907.' }),
    labeler: t('c-rebar-rutabaga:kitchen.max.capLabeler', { defaultValue: 'A labelling machine that pastes the top labels on sardine and herring cans.' }),
    locomotive: t('c-rebar-rutabaga:kitchen.max.capLocomotive', {
      defaultValue: 'A trademark for canned corn, sauerkraut and tomatoes, Klindt-Geiger Canning Co., registered 27 July 1909.',
    }),
    semaphore: t('c-rebar-rutabaga:kitchen.max.capSemaphore', { defaultValue: 'A semaphore arm for a block signal, from a 1905 manual of railway engineering.' }),
    munkedal: t('c-rebar-rutabaga:kitchen.max.capMunkedal', {
      defaultValue: 'The track panel at Munkedal station on the Bohus Line, which runs from Göteborg to Strömstad and opened in stages from 1903 to 1907.',
    }),
    modelboard: t('c-rebar-rutabaga:kitchen.max.capModelboard', {
      defaultValue: 'The interlocking machine and its model board, South Station Tower No. 1, Boston. Every lever is a route, like every docket is a plate.',
    }),
    radish: t('c-rebar-rutabaga:kitchen.max.capRadish', { defaultValue: 'A radish plant, seed and flower, late 18th century. The Met.' }),
    eggplant: t('c-rebar-rutabaga:kitchen.max.capEggplant', { defaultValue: 'Botanical plate with a flowering eggplant, Chelsea porcelain, about 1755. The Met.' }),
    tomato: t('c-rebar-rutabaga:kitchen.max.capTomato', { defaultValue: 'Brandywine tomato, from Johnson and Stokes’s garden and farm manual, Philadelphia, 1890.' }),
    chou: t('c-rebar-rutabaga:kitchen.max.capChou', { defaultValue: 'Chou Milan de Norvège, a Norwegian savoy cabbage, Vilmorin-Andrieux, 1883.' }),
    citron: t('c-rebar-rutabaga:kitchen.max.capCitron', { defaultValue: 'Katsushika Hokusai, Buddha’s Hand Citron, mid-19th century. The Met.' }),
    vendor: t('c-rebar-rutabaga:kitchen.max.capVendor', { defaultValue: 'A street seller from The Cries of Madrid, Miguel Gamborino, 1809 to 1817.' }),
    cuneiform: t('c-rebar-rutabaga:kitchen.max.capCuneiform', {
      defaultValue: 'A clay tablet recording rations of beer, bread, oil and onions for messengers, about 2028 BCE. The oldest docket here.',
    }),
  };
}
