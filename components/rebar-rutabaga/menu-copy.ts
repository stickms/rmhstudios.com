/**
 * The menu page's added words (the maximalist redesign, docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Menu"): for every course a specimen label (the ingredients' binomials, a true "the size of…" and the bath in one
 * sentence), the margin glossary and the picture captions. Every outside-world fact is sourced, one line each, in
 * `sources/menu.md`.
 *
 * Written like `copy.ts`, and for the same reason: literal keys with the namespace in front, one per string, because
 * `i18next-cli` cannot read a computed key. The binomials are scientific names, the same in every language, so they
 * are data; the common name beside each goes through `t()`.
 */
import type { TFunction } from 'i18next';

export interface Binomial {
  /** The scientific name, set in italics. */
  sci: string;
  /** What the guest knows it as. */
  common: string;
}

export interface SpecimenText {
  latin: Binomial[];
  /** A real object of the same diameter. */
  sizeOf: string;
  /** The bath, as chemistry, in one sentence. */
  chemistry: string;
}

/** The label pinned to each course. Keys match `Course.id`. */
export function specimenText(id: string, t: TFunction): SpecimenText {
  switch (id) {
    case 'birch-caviar':
      return {
        latin: [
          { sci: 'Betula pendula', common: t('c-rebar-rutabaga:menu.max.birch-caviar.l1', { defaultValue: 'silver birch, for the sap' }) },
          { sci: 'Laminaria hyperborea', common: t('c-rebar-rutabaga:menu.max.birch-caviar.l2', { defaultValue: 'kelp, for the alginate' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.birch-caviar.size', {
          defaultValue: 'The lead of a draughting pencil, which is 2 mm thick.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.birch-caviar.chem', {
          defaultValue:
            'Calcium ions from the bath lock pairs of alginate chains together, and the skin keeps growing inward after the bath, so a pearl this small is eaten at once.',
        }),
      };
    case 'rye-espuma':
      return {
        latin: [
          { sci: 'Secale cereale', common: t('c-rebar-rutabaga:menu.max.rye-espuma.l1', { defaultValue: 'rye' }) },
          { sci: 'Glycine max', common: t('c-rebar-rutabaga:menu.max.rye-espuma.l2', { defaultValue: 'soy, for the lecithin' }) },
          { sci: 'Bos taurus', common: t('c-rebar-rutabaga:menu.max.rye-espuma.l3', { defaultValue: 'cow, for the butter' }) },
          { sci: 'Gelidium', common: t('c-rebar-rutabaga:menu.max.rye-espuma.l4', { defaultValue: 'red seaweed, for the agar' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.rye-espuma.size', {
          defaultValue: 'A two-euro coin, 25.75 mm across.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.rye-espuma.chem', {
          defaultValue:
            'Lecithin molecules stand in every bubble wall with one end in the liquid and one in the air, which holds the foam up until it drains.',
        }),
      };
    case 'oyster-reverse':
      return {
        latin: [
          { sci: 'Ostrea edulis', common: t('c-rebar-rutabaga:menu.max.oyster-reverse.l1', { defaultValue: 'European flat oyster' }) },
          { sci: 'Laminaria hyperborea', common: t('c-rebar-rutabaga:menu.max.oyster-reverse.l2', { defaultValue: 'kelp, for the alginate' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.oyster-reverse.size', {
          defaultValue: 'A twenty-cent euro coin, 22.25 mm across.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.oyster-reverse.chem', {
          defaultValue:
            'The calcium travels outward from the liquor into the alginate bath, so the skin grows only on the outside and stops when it is rinsed.',
        }),
      };
    case 'rutabaga-400':
      return {
        latin: [
          {
            sci: 'Brassica napus var. napobrassica',
            common: t('c-rebar-rutabaga:menu.max.rutabaga-400.l1', { defaultValue: 'rutabaga, or swede' }),
          },
          { sci: 'Laminaria hyperborea', common: t('c-rebar-rutabaga:menu.max.rutabaga-400.l2', { defaultValue: 'kelp, for the alginate' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.rutabaga-400.size', {
          defaultValue: 'A table-tennis ball from before October 2000, when the 38 mm ball gave way to the 40 mm one.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.rutabaga-400.chem', {
          defaultValue:
            'Calcium lactate in the consommé meets the alginate bath and a skin forms from the outside only; three minutes makes it strong enough to carry 38 mm of liquid.',
        }),
      };
    case 'cod-nitro':
      return {
        latin: [
          { sci: 'Gadus morhua', common: t('c-rebar-rutabaga:menu.max.cod-nitro.l1', { defaultValue: 'Atlantic cod' }) },
          { sci: 'Aspergillus oryzae', common: t('c-rebar-rutabaga:menu.max.cod-nitro.l2', { defaultValue: 'koji mould' }) },
          { sci: 'Hordeum vulgare', common: t('c-rebar-rutabaga:menu.max.cod-nitro.l3', { defaultValue: 'barley' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.cod-nitro.size', {
          defaultValue: 'The jack in pétanque, 30 mm across under the international rules, give or take a millimetre.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.cod-nitro.chem', {
          defaultValue:
            'Liquid nitrogen boils at −195.8 °C, so a cushion of its own vapour wraps the warm sauce and it freezes from the outside in without getting wet.',
        }),
      };
    case 'marrow-pearls':
      return {
        latin: [
          { sci: 'Bos taurus', common: t('c-rebar-rutabaga:menu.max.marrow-pearls.l1', { defaultValue: 'beef, for the marrow' }) },
          { sci: 'Vaccinium vitis-idaea', common: t('c-rebar-rutabaga:menu.max.marrow-pearls.l2', { defaultValue: 'lingonberry' }) },
          { sci: 'Sphingomonas elodea', common: t('c-rebar-rutabaga:menu.max.marrow-pearls.l3', { defaultValue: 'the bacterium that makes gellan' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.marrow-pearls.size', {
          defaultValue: 'An airsoft pellet, 6 mm.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.marrow-pearls.chem', {
          defaultValue:
            'Gellan cooled while it is stirred sets as countless tiny gel particles, so the purée pours when moved and holds a pearl still when left alone.',
        }),
      };
    case 'reindeer-smoke':
      return {
        latin: [
          { sci: 'Rangifer tarandus', common: t('c-rebar-rutabaga:menu.max.reindeer-smoke.l1', { defaultValue: 'reindeer' }) },
          { sci: 'Juniperus communis', common: t('c-rebar-rutabaga:menu.max.reindeer-smoke.l2', { defaultValue: 'juniper, for the smoke' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.reindeer-smoke.size', {
          defaultValue: 'Six millimetres short of a table-tennis ball, which has been 40 mm since 2000.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.reindeer-smoke.chem', {
          defaultValue:
            'Calcium lactate inside, alginate outside, for two minutes. The calcium crosses outward into the bath and sets a skin that stops growing once rinsed.',
        }),
      };
    case 'cloudberry-frozen':
      return {
        latin: [
          { sci: 'Rubus chamaemorus', common: t('c-rebar-rutabaga:menu.max.cloudberry-frozen.l1', { defaultValue: 'cloudberry' }) },
          { sci: 'Bos taurus', common: t('c-rebar-rutabaga:menu.max.cloudberry-frozen.l2', { defaultValue: 'cow, for the milk' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.cloudberry-frozen.size', {
          defaultValue: 'A British two-pound coin, 28.4 mm across.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.cloudberry-frozen.chem', {
          defaultValue:
            'The core is frozen solid before it meets the alginate, so the skin sets round a true shape, and the calcium-rich middle melts back to fruit.',
        }),
      };
    default:
      return {
        latin: [
          { sci: 'Theobroma cacao', common: t('c-rebar-rutabaga:menu.max.gravel.l1', { defaultValue: 'cacao' }) },
          { sci: 'Fagopyrum esculentum', common: t('c-rebar-rutabaga:menu.max.gravel.l2', { defaultValue: 'buckwheat' }) },
          { sci: 'Hordeum vulgare', common: t('c-rebar-rutabaga:menu.max.gravel.l3', { defaultValue: 'barley, for the black malt' }) },
          { sci: 'Manihot esculenta', common: t('c-rebar-rutabaga:menu.max.gravel.l4', { defaultValue: 'cassava, for the maltodextrin' }) },
        ],
        sizeOf: t('c-rebar-rutabaga:menu.max.gravel.size', {
          defaultValue: 'An 8 mm reinforcing bar seen end on, one of the standard rebar sizes.',
        }),
        chemistry: t('c-rebar-rutabaga:menu.max.gravel.chem', {
          defaultValue:
            'Maltodextrin from cassava starch soaks up fat and stays a dry powder, then dissolves on the tongue and gives the fat back.',
        }),
      };
  }
}

export interface GlossEntry {
  term: string;
  body: string;
}

/** The margin glossary: the words the bath uses, each with where it came from. */
export function glossary(t: TFunction): GlossEntry[] {
  return [
    {
      term: t('c-rebar-rutabaga:menu.max.g.hydrocolloid', { defaultValue: 'Hydrocolloid' }),
      body: t('c-rebar-rutabaga:menu.max.g.hydrocolloidBody', {
        defaultValue: 'Anything that thickens or sets water into a gel. Every sphere on the menu is held up by one.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.spherification', { defaultValue: 'Spherification' }),
      body: t('c-rebar-rutabaga:menu.max.g.spherificationBody', {
        defaultValue: 'Worked out at Unilever by William Peschardt in the 1940s, and brought into restaurant kitchens by elBulli in 2003.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.alginate', { defaultValue: 'Sodium alginate' }),
      body: t('c-rebar-rutabaga:menu.max.g.alginateBody', {
        defaultValue: 'Extracted from brown seaweeds such as Laminaria, Ascophyllum and Macrocystis. Discovered by the chemist E. C. C. Stanford in 1881.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.eggbox', { defaultValue: 'Egg-box model' }),
      body: t('c-rebar-rutabaga:menu.max.g.eggboxBody', {
        defaultValue: 'Calcium sets alginate with each ion sitting between two chains, like an egg in its box. Proposed by Grant, Morris, Rees, Smith and Thom in 1973.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.calcium', { defaultValue: 'Chloride and lactate' }),
      body: t('c-rebar-rutabaga:menu.max.g.calciumBody', {
        defaultValue: 'Two calcium salts. The chloride is bitter, so it stays in the bath; the lactate tastes of almost nothing, so it goes into the food.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.fluidgel', { defaultValue: 'Fluid gel' }),
      body: t('c-rebar-rutabaga:menu.max.g.fluidgelBody', {
        defaultValue: 'Explained by Ian Norton, David Jarvis and Tim Foster at Unilever in 1999. A gel set while sheared breaks into particles that still pour.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.gellan', { defaultValue: 'Gellan' }),
      body: t('c-rebar-rutabaga:menu.max.g.gellanBody', {
        defaultValue: 'Made by the bacterium Sphingomonas elodea, which Kelco found in 1978 on plant tissue from a Pennsylvania pond.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.lecithin', { defaultValue: 'Lecithin' }),
      body: t('c-rebar-rutabaga:menu.max.g.lecithinBody', {
        defaultValue: 'From the Greek lekithos, egg yolk. Théodore Gobley first isolated it, from yolk, in 1845. Ours is from soy.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.agar', { defaultValue: 'Agar' }),
      body: t('c-rebar-rutabaga:menu.max.g.agarBody', {
        defaultValue: 'A gel from red seaweeds such as Gelidium and Gracilaria. It sets the butter gel of course two.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.leidenfrost', { defaultValue: 'Leidenfrost effect' }),
      body: t('c-rebar-rutabaga:menu.max.g.leidenfrostBody', {
        defaultValue: 'A liquid far below the temperature of what it touches boils into a cushion of vapour. Johann Gottlob Leidenfrost described it in 1756.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.maltodextrin', { defaultValue: 'Maltodextrin' }),
      body: t('c-rebar-rutabaga:menu.max.g.maltodextrinBody', {
        defaultValue: 'A starch cut short by enzymes, from corn, potato, rice or cassava. It turns oil and fat into a powder that flows.',
      }),
    },
    {
      term: t('c-rebar-rutabaga:menu.max.g.aerogel', { defaultValue: 'Aerogel' }),
      body: t('c-rebar-rutabaga:menu.max.g.aerogelBody', {
        defaultValue: 'Samuel Kistler made the first in 1931 by drying a gel without letting it collapse. Course nine borrows the name.',
      }),
    },
  ];
}

/** Captions for the pictures on the menu page: what each one is, where and when it was made. */
export function menuCaptions(t: TFunction) {
  return {
    maule: t('c-rebar-rutabaga:menu.max.cap.maule', { defaultValue: 'Maule’s seed catalogue, Philadelphia, 1898' }),
    burpee: t('c-rebar-rutabaga:menu.max.cap.burpee', { defaultValue: 'Burpee’s Farm Annual, 1887: beet, lettuce, wax beans' }),
    melon: t('c-rebar-rutabaga:menu.max.cap.melon', { defaultValue: 'Burpee’s Mammoth Ironclad watermelon, 1885' }),
    wpa: t('c-rebar-rutabaga:menu.max.cap.wpa', { defaultValue: 'Herbert Bayer, “Grow it yourself”, a wartime poster' }),
    jarDeer: t('c-rebar-rutabaga:menu.max.cap.jarDeer', { defaultValue: 'Pharmacy jar, Italy, 1400s' }),
    jarGreen: t('c-rebar-rutabaga:menu.max.cap.jarGreen', { defaultValue: 'Pharmacy jar, tin-glazed earthenware' }),
    orciuolo: t('c-rebar-rutabaga:menu.max.cap.orciuolo', { defaultValue: 'Apothecary jar (orciuolo), Giunta di Tugio, probably 1431' }),
    jarBlue: t('c-rebar-rutabaga:menu.max.cap.jarBlue', { defaultValue: 'Apothecary jar, Mexico, about 1840' }),
    lavoisier: t('c-rebar-rutabaga:menu.max.cap.lavoisier', { defaultValue: 'Lavoisier, Traité élémentaire de chimie, 1789, plate VII' }),
    bench: t('c-rebar-rutabaga:menu.max.cap.bench', { defaultValue: 'Lavoisier’s apparatus, engraved for the Traité, 1789' }),
    kuttrolf: t('c-rebar-rutabaga:menu.max.cap.kuttrolf', { defaultValue: 'Kuttrolf flask, green glass, Germany, 1400s' }),
    quartz: t('c-rebar-rutabaga:menu.max.cap.quartz', { defaultValue: 'James Sowerby, British Mineralogy, 1802' }),
    geode: t('c-rebar-rutabaga:menu.max.cap.geode', { defaultValue: 'A crystal-lined cavity, British Mineralogy, 1802' }),
    crystal: t('c-rebar-rutabaga:menu.max.cap.crystal', { defaultValue: 'Rock-crystal sphere pendant, Hunnic or Frankish, 4th–5th century' }),
    spumellaria: t('c-rebar-rutabaga:menu.max.cap.spumellaria', { defaultValue: 'Ernst Haeckel, Spumellaria, Kunstformen der Natur, 1904' }),
    challenger: t('c-rebar-rutabaga:menu.max.cap.challenger', { defaultValue: 'Radiolaria for the Challenger Report, engraved by Adolf Giltsch' }),
    issSphere: t('c-rebar-rutabaga:menu.max.cap.issSphere', { defaultValue: 'A sphere of coloured water, International Space Station, Expedition 72' }),
    issFizz: t('c-rebar-rutabaga:menu.max.cap.issFizz', { defaultValue: 'A sphere of water fizzing round an antacid tablet, in orbit' }),
    insects: t('c-rebar-rutabaga:menu.max.cap.insects', { defaultValue: 'Johannes Bronckhorst, Studies of Insects, Netherlands' }),
    cabbage: t('c-rebar-rutabaga:menu.max.cap.cabbage', { defaultValue: 'Cabbage and beetle, carved wood, Qing dynasty, mid-1700s' }),
    cloudberry: t('c-rebar-rutabaga:menu.max.cap.cloudberry', { defaultValue: 'Rubus chamaemorus, from Britton and Brown’s Illustrated Flora' }),
    coal: t('c-rebar-rutabaga:menu.max.cap.coal', { defaultValue: 'A mineral specimen, British Mineralogy, 1802' }),
    flask: t('c-rebar-rutabaga:menu.max.cap.flask', { defaultValue: 'An Erlenmeyer flask, drawn by Ryan Kissinger for NIH BioArt' }),
    seedcat: t('c-rebar-rutabaga:menu.max.cap.seedcat', { defaultValue: 'Nebraska Seed Co. catalogue, 1899: its exposition gold-medal diploma' }),
    seedcorn: t('c-rebar-rutabaga:menu.max.cap.seedcorn', { defaultValue: 'A Federal Reserve Bank of Minneapolis poster telling farmers to save seed corn' }),
    bubbles: t('c-rebar-rutabaga:menu.max.cap.bubbles', { defaultValue: 'Édouard Manet, Boy Blowing Soap Bubbles, 1868–69' }),
    egg: t('c-rebar-rutabaga:menu.max.cap.egg', { defaultValue: 'Odilon Redon, The Egg, 1885' }),
    cranes: t('c-rebar-rutabaga:menu.max.cap.cranes', { defaultValue: 'Hokusai, Cranes on snow-covered pine, about 1834' }),
    watch: t('c-rebar-rutabaga:menu.max.cap.watch', { defaultValue: 'Hiroshige, Pocket watch, about 1823' }),
    comet: t('c-rebar-rutabaga:menu.max.cap.comet', { defaultValue: 'The Comet of 1811, a print published by T. Moon' }),
    jupiter: t('c-rebar-rutabaga:menu.max.cap.jupiter', { defaultValue: 'Jupiter’s Great Red Spot, NASA/JPL' }),
    cod: t('c-rebar-rutabaga:menu.max.cap.cod', { defaultValue: 'Codfish, a cigarette card, 1889' }),
    herring: t('c-rebar-rutabaga:menu.max.cap.herring', { defaultValue: 'Herring, a cigarette card, 1888' }),
    reindeer: t('c-rebar-rutabaga:menu.max.cap.reindeer', { defaultValue: 'Reindeer, a cigarette card, 1890' }),
    bass: t('c-rebar-rutabaga:menu.max.cap.bass', { defaultValue: 'Winslow Homer, Life-Size Black Bass, 1904' }),
    copperpot: t('c-rebar-rutabaga:menu.max.cap.copperpot', { defaultValue: 'François Bonvin, a copper pot and ladle, 1879' }),
    zodiaque: t('c-rebar-rutabaga:menu.max.cap.zodiaque', { defaultValue: 'Alphonse Mucha, Zodiaque, for La Plume, 1896' }),
    revue: t('c-rebar-rutabaga:menu.max.cap.revue', { defaultValue: 'Toulouse-Lautrec, La revue blanche, 1895' }),
    herald: t('c-rebar-rutabaga:menu.max.cap.herald', { defaultValue: 'W. W. Denslow, a Chicago Times-Herald poster' }),
    market: t('c-rebar-rutabaga:menu.max.cap.market', { defaultValue: 'Frans Snyders, a market still life, 1614' }),
    treasures: t('c-rebar-rutabaga:menu.max.cap.treasures', { defaultValue: 'Hans Makart, Treasures of the Sea, about 1870' }),
    shell: t('c-rebar-rutabaga:menu.max.cap.shell', { defaultValue: 'Rembrandt, The Shell, 1650' }),
    eggs: t('c-rebar-rutabaga:menu.max.cap.eggs', { defaultValue: 'Still life with eggs and a leg of mutton, France, 1780s' }),
    strawberries: t('c-rebar-rutabaga:menu.max.cap.strawberries', { defaultValue: 'Raphaelle Peale, Strawberries, Nuts, &c., 1822' }),
    ptarmigan: t('c-rebar-rutabaga:menu.max.cap.ptarmigan', { defaultValue: 'Edwin Landseer, a roebuck and two ptarmigan' }),
    wave: t('c-rebar-rutabaga:menu.max.cap.wave', { defaultValue: 'Hokusai, Under the Wave off Kanagawa' }),
    moonjar: t('c-rebar-rutabaga:menu.max.cap.moonjar', { defaultValue: 'Moon jar, Korea, Joseon dynasty' }),
    nautilus: t('c-rebar-rutabaga:menu.max.cap.nautilus', { defaultValue: 'Nautilus shell cup, about 1600' }),
    ostrich: t('c-rebar-rutabaga:menu.max.cap.ostrich', { defaultValue: 'Ostrich cup, marked by John Spilman, 1590–91' }),
  };
}
