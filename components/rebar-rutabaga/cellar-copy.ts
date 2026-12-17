/**
 * The cellar's new words (the maximalist redesign, "Cellar"): the ground at each depth, the grape, soil and note of
 * every rack, the bottles by region, and a caption for every picture. Keys are `cellar.max.*` in `c-rebar-rutabaga`,
 * each literal so `pnpm i18n:extract` can read it. Outside-world facts are sourced in `sources/cellar.md`; house facts
 * are marked there.
 */
import type { TFunction } from 'i18next';
import type { CourseId } from '@/lib/rebar-rutabaga/course-ids';
import type { RegionId, StratumId } from '@/lib/rebar-rutabaga/cellar-strata';

export interface StratumText {
  name: string;
  fact: string;
}

/** The ground under the hall, layer by layer: its name and one true thing about Göteborg's ground at that layer. */
export function stratumText(id: StratumId, t: TFunction): StratumText {
  switch (id) {
    case 'fill':
      return {
        name: t('cellar.max.fillName', { defaultValue: 'Concrete and fill' }),
        fact: t('cellar.max.fillFact', {
          defaultValue:
            'Göteborg was laid out on soft river clay. In 1622, while the city was still being founded, a landslide silted up the Stora Hamnkanalen so badly that large ships could no longer use it.',
        }),
      };
    case 'crust':
      return {
        name: t('cellar.max.crustName', { defaultValue: 'The weathered top of the clay' }),
        fact: t('cellar.max.crustFact', {
          defaultValue:
            'Near the surface the lime has weathered out of Göteborg’s clay. Lower down, the same clay still holds its calcium carbonate.',
        }),
      };
    case 'clay':
      return {
        name: t('cellar.max.clayName', { defaultValue: 'Grey glacial clay' }),
        fact: t('cellar.max.clayFact', {
          defaultValue:
            'The ice left Göteborg between 16,000 and 14,500 years ago, and this clay settled out of an arctic sea over the next 3,000 years. In the Göta älv valley it is 50 to 100 metres thick.',
        }),
      };
    case 'water':
      return {
        name: t('cellar.max.waterName', { defaultValue: 'The water table' }),
        fact: t('cellar.max.waterFact', {
          defaultValue:
            'Many of Göteborg’s older buildings stand on wooden piles. While the clay round them stays waterlogged they last; if the groundwater drops and the clay dries, soft-rot fungi start on the wood.',
        }),
      };
    case 'store':
      return {
        name: t('cellar.max.storeName', { defaultValue: 'Quick clay' }),
        fact: t('cellar.max.storeFact', {
          defaultValue:
            'Salt washed out of a clay laid down in the sea leaves it quick: stirred, it turns to liquid. Göteborg’s clays pass 100 on that scale in places. In 1977 a landslide south of Tuve church killed eight people and destroyed 65 homes.',
        }),
      };
    default:
      return {
        name: t('cellar.max.rockName', { defaultValue: 'Gneiss and granite' }),
        fact: t('cellar.max.rockFact', {
          defaultValue:
            'Under the clay lies bedrock between 900 and 1,600 million years old, folded by two collisions of continents about 1,550 and 1,050 million years ago. The Göta älv runs along a great fault in it, the Göta älv zone.',
        }),
      };
  }
}

export interface RackText {
  /** The grape, or what the glass is made from when it is not wine. */
  grape: string;
  soil: string;
  /** What the juice pairing is pressed or brewed from. */
  fruit: string;
  note: string;
}

/** Each rack's grape, soil, juice fruit and note. Soils of named regions are sourced; the rest is the house's. */
export function rackText(id: CourseId, t: TFunction): RackText {
  switch (id) {
    case 'birch-caviar':
      return {
        grape: t('cellar.max.rack.birch-caviar.grape', { defaultValue: 'No wine, so no grape' }),
        soil: t('cellar.max.rack.birch-caviar.soil', { defaultValue: 'Stony till under the birches north of Alingsås' }),
        fruit: t('cellar.max.rack.birch-caviar.fruit', { defaultValue: 'Silver birch sap (Betula pendula)' }),
        note: t('cellar.max.rack.birch-caviar.note', { defaultValue: 'The sap is drawn the same eleven days as the caviar’s, and poured cold.' }),
      };
    case 'rye-espuma':
      return {
        grape: t('cellar.max.rack.rye-espuma.grape', { defaultValue: 'No grape: barley and hops' }),
        soil: t('cellar.max.rack.rye-espuma.soil', { defaultValue: 'Clay plain of Västergötland' }),
        fruit: t('cellar.max.rack.rye-espuma.fruit', { defaultValue: 'Rye (Secale cereale)' }),
        note: t('cellar.max.rack.rye-espuma.note', { defaultValue: 'The one brewed glass of the night, because the course is bread.' }),
      };
    case 'oyster-reverse':
      return {
        grape: t('cellar.max.rack.oyster-reverse.grape', { defaultValue: 'Riesling' }),
        soil: t('cellar.max.rack.oyster-reverse.soil', { defaultValue: 'Blue Devonian slate' }),
        fruit: t('cellar.max.rack.oyster-reverse.fruit', { defaultValue: 'Green apple and sorrel' }),
        note: t('cellar.max.rack.oyster-reverse.note', { defaultValue: 'All acid and stone, which is what an oyster asks of a glass.' }),
      };
    case 'rutabaga-400':
      return {
        grape: t('cellar.max.rack.rutabaga-400.grape', { defaultValue: 'Savagnin' }),
        soil: t('cellar.max.rack.rutabaga-400.soil', { defaultValue: 'Grey Jura marl' }),
        fruit: t('cellar.max.rack.rutabaga-400.fruit', { defaultValue: 'Rutabaga, roasted (Brassica napus)' }),
        note: t('cellar.max.rack.rutabaga-400.note', { defaultValue: 'Nutty and a little oxidised; it meets the 400 days halfway.' }),
      };
    case 'cod-nitro':
      return {
        grape: t('cellar.max.rack.cod-nitro.grape', { defaultValue: 'Chardonnay' }),
        soil: t('cellar.max.rack.cod-nitro.soil', { defaultValue: 'Kimmeridgian limestone and clay, full of fossil oyster shells' }),
        fruit: t('cellar.max.rack.cod-nitro.fruit', { defaultValue: 'Pear and celeriac' }),
        note: t('cellar.max.rack.cod-nitro.note', { defaultValue: 'Cold and chalky; the frozen butter needs its acid.' }),
      };
    case 'marrow-pearls':
      return {
        grape: t('cellar.max.rack.marrow-pearls.grape', { defaultValue: 'Blaufränkisch' }),
        soil: t('cellar.max.rack.marrow-pearls.soil', { defaultValue: 'Heavy loam and clay of Mittelburgenland' }),
        fruit: t('cellar.max.rack.marrow-pearls.fruit', { defaultValue: 'Lingonberry (Vaccinium vitis-idaea)' }),
        note: t('cellar.max.rack.marrow-pearls.note', { defaultValue: 'Dark fruit and pepper, to stand beside the sour berries.' }),
      };
    case 'reindeer-smoke':
      return {
        grape: t('cellar.max.rack.reindeer-smoke.grape', { defaultValue: 'Syrah' }),
        soil: t('cellar.max.rack.reindeer-smoke.soil', { defaultValue: 'Granite' }),
        fruit: t('cellar.max.rack.reindeer-smoke.fruit', { defaultValue: 'Juniper and blackcurrant leaf' }),
        note: t('cellar.max.rack.reindeer-smoke.note', { defaultValue: 'Granite under those vines, granite and gneiss under this hall.' }),
      };
    case 'cloudberry-frozen':
      return {
        grape: t('cellar.max.rack.cloudberry-frozen.grape', { defaultValue: 'No grape: sea buckthorn' }),
        soil: t('cellar.max.rack.cloudberry-frozen.soil', { defaultValue: 'Sand and gravel by the sea' }),
        fruit: t('cellar.max.rack.cloudberry-frozen.fruit', { defaultValue: 'Sea buckthorn (Hippophae rhamnoides)' }),
        note: t('cellar.max.rack.cloudberry-frozen.note', { defaultValue: 'The same glass both ways: no wine is cold enough for the cloudberry.' }),
      };
    default:
      return {
        grape: t('cellar.max.rack.gravel.grape', { defaultValue: 'No grape: coffee (Coffea arabica)' }),
        soil: t('cellar.max.rack.gravel.soil', { defaultValue: 'Volcanic loam, this season’s beans' }),
        fruit: t('cellar.max.rack.gravel.fruit', { defaultValue: 'Coffee cherry, roasted' }),
        note: t('cellar.max.rack.gravel.note', { defaultValue: 'Roasted the week it is poured, by Kaffeverket.' }),
      };
  }
}

/** The store's bottles by region (house facts). */
export function regionName(id: RegionId, t: TFunction): string {
  switch (id) {
    case 'mosel':
      return t('cellar.max.region.mosel', { defaultValue: 'Mosel' });
    case 'loire':
      return t('cellar.max.region.loire', { defaultValue: 'The Loire' });
    case 'jura':
      return t('cellar.max.region.jura', { defaultValue: 'Jura' });
    case 'chablis':
      return t('cellar.max.region.chablis', { defaultValue: 'Chablis' });
    case 'rhone':
      return t('cellar.max.region.rhone', { defaultValue: 'Northern Rhône' });
    case 'burgenland':
      return t('cellar.max.region.burgenland', { defaultValue: 'Burgenland' });
    case 'champagne':
      return t('cellar.max.region.champagne', { defaultValue: 'Champagne' });
    case 'sweden':
      return t('cellar.max.region.sweden', { defaultValue: 'Skåne and Gotland' });
    default:
      return t('cellar.max.region.elsewhere', { defaultValue: 'Everywhere else' });
  }
}

export type CellarPic =
  | 'hamngatan'
  | 'headframe'
  | 'grapes'
  | 'nautilus'
  | 'whitescave'
  | 'mammoth'
  | 'ammonite'
  | 'trilobite'
  | 'trilobite2'
  | 'crystal'
  | 'bothnia'
  | 'aurora'
  | 'medusa'
  | 'siphon'
  | 'tracho'
  | 'ophio'
  | 'ascidia'
  | 'radiolaria'
  | 'boxfish'
  | 'ceratias'
  | 'caulophryne';

/** A short caption for every picture: what it is, and one true thing about it. */
export function cellarCaptions(t: TFunction): Record<CellarPic, string> {
  return {
    hamngatan: t('cellar.max.cap.hamngatan', { defaultValue: 'Göteborg’s canal between Norra and Södra Hamngatan, a photochrom of 1890 to 1906. The city stands on clay.' }),
    headframe: t('cellar.max.cap.headframe', { defaultValue: 'Section of a mine shaft house, Stanley Mines, Idaho Springs, Colorado.' }),
    grapes: t('cellar.max.cap.grapes', { defaultValue: 'Grapes and vine leaves, an ornament drawing in ink and wash by Alfred Crowquill, 1845 to 1870.' }),
    nautilus: t('cellar.max.cap.nautilus', { defaultValue: 'A nautilus shell set as a cup in 1602. Ammonites, its distant cousins, died out 66 million years ago.' }),
    whitescave: t('cellar.max.cap.whitescave', { defaultValue: 'White’s Cave, Kentucky: a stalactite curtain, on a stereograph.' }),
    mammoth: t('cellar.max.cap.mammoth', { defaultValue: 'Mammoth Cave, Kentucky, at the end of the long route.' }),
    ammonite: t('cellar.max.cap.ammonite', { defaultValue: 'Ammonites, from Ernst Haeckel’s Kunstformen der Natur (1899–1904).' }),
    trilobite: t('cellar.max.cap.trilobite', { defaultValue: 'A trilobite, engraved for a natural history of fossil crustaceans. The last trilobites died about 252 million years ago.' }),
    trilobite2: t('cellar.max.cap.trilobite2', { defaultValue: 'Rolled trilobites, from the same plates.' }),
    crystal: t('cellar.max.cap.crystal', { defaultValue: 'A rock crystal scent bottle, Cypriot or Phoenician, 5th to 2nd century BCE. Rock crystal is quartz, as in granite and gneiss.' }),
    bothnia: t('cellar.max.cap.bothnia', { defaultValue: 'A plankton bloom in the south of the Gulf of Bothnia, seen from orbit by NASA.' }),
    aurora: t('cellar.max.cap.aurora', { defaultValue: 'The aurora over the Earth, from the International Space Station.' }),
    medusa: t('cellar.max.cap.medusa', { defaultValue: 'A jellyfish from Haeckel’s Discomedusae plate.' }),
    siphon: t('cellar.max.cap.siphon', { defaultValue: 'Siphonophores: colonies of many bodies that live as one animal. Haeckel’s Siphonophorae.' }),
    tracho: t('cellar.max.cap.tracho', { defaultValue: 'Trachymedusae, Haeckel.' }),
    ophio: t('cellar.max.cap.ophio', { defaultValue: 'Brittle stars, Haeckel’s Ophiodea.' }),
    ascidia: t('cellar.max.cap.ascidia', { defaultValue: 'Sea squirts, Haeckel’s Ascidiae.' }),
    radiolaria: t('cellar.max.cap.radiolaria', { defaultValue: 'Radiolarians: single cells with glass skeletons. Haeckel’s Stephoidea.' }),
    boxfish: t('cellar.max.cap.boxfish', { defaultValue: 'Bony fishes, Haeckel’s Teleostei.' }),
    ceratias: t('cellar.max.cap.ceratias', { defaultValue: 'Ceratias holboelli, a deep-sea anglerfish that fishes with a lure of light.' }),
    caulophryne: t('cellar.max.cap.caulophryne', { defaultValue: 'Caulophryne, a fanfin anglerfish.' }),
  };
}

/** The rest of the cellar's new words. */
export function cellarWords(t: TFunction) {
  return {
    grape: t('cellar.max.grape', { defaultValue: 'Grape' }),
    soil: t('cellar.max.soil', { defaultValue: 'Soil' }),
    fruit: t('cellar.max.fruit', { defaultValue: 'Made from' }),
    colNote: t('cellar.max.colNote', { defaultValue: 'Note' }),
    ground: t('cellar.max.ground', { defaultValue: 'The ground here' }),
    waterKicker: t('cellar.max.waterKicker', { defaultValue: 'The water table' }),
    waterTitle: t('cellar.max.waterTitle', { defaultValue: 'Below the last rack, the clay is wet.' }),
    waterBody: t('cellar.max.waterBody', {
      defaultValue:
        'The groundwater under the hall stands about 2.4 metres down, and the store sits in it. The foundry’s engineers set the pit in watertight concrete, which is why it holds eleven degrees and never floods.',
    }),
    waterRule: t('cellar.max.waterRule', {
      defaultValue: 'A building site in Göteborg is often allowed to lower the groundwater round it by no more than 30 centimetres.',
    }),
    shells: t('cellar.max.shells', {
      defaultValue: 'The younger clay above the glacial clay holds shells of warmer-water animals. Oyster shells have been found in it.',
    }),
    shoreline: t('cellar.max.shoreline', {
      defaultValue: 'After the ice the sea stood 90 to 100 metres above today’s level here. The land is still rising, about 2 mm a year.',
    }),
    rockDepth: t('cellar.max.rockDepth', { defaultValue: '50 to 100 m, in the valley' }),
    rockKicker: t('cellar.max.rockKicker', { defaultValue: 'Far below the store' }),
    deepTitle: t('cellar.max.deepTitle', { defaultValue: 'Every layer of this clay was once a sea floor.' }),
    deepBody: t('cellar.max.deepBody', {
      defaultValue:
        'Down in the dark, most animals make their own light. In a survey of the water off California from the surface to 4,000 metres, three in four animals seen could.',
    }),
    regionsTitle: t('cellar.max.regionsTitle', { defaultValue: 'The 1,400, by region' }),
    regionsNote: t('cellar.max.regionsNote', { defaultValue: 'Each region has its own colour and its own shape of speck.' }),
    bottlesCaption: t('cellar.max.bottlesCaption', { defaultValue: 'One speck for each bottle, lying in bands by region.' }),
    bottlesLabel: t('cellar.max.bottlesLabel', {
      defaultValue: 'A field of 1,400 irregular specks in bands of colour, one for each bottle in the store, grouped by region.',
    }),
    gaugeDepth: t('cellar.max.gaugeDepth', { defaultValue: 'Depth' }),
    gaugeTemp: t('cellar.max.gaugeTemp', { defaultValue: 'Air' }),
  };
}
