/**
 * Rebar & Rutabaga, the house page's scrapbook (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "House"). Beside every date on the rail, what
 * else happened that year in Göteborg and in the world; on every load a scrapbook caption (the picture pinned beside
 * it, named as its collection names it) and a ticket stub (a house fact). Written out as literal `t()` calls, one per
 * string, because the extractor cannot see a computed key. Every outside-world fact is sourced in `sources/house.md`;
 * the stubs are house facts and follow `HousePage.tsx`'s loads and `copy.ts`.
 */
import type { TFunction } from 'i18next';

/** A picture of the page's collage: its file stem under `public/rebar-rutabaga/collage/house/`, its two widths and
 * its height at the small width. */
export interface HousePic {
  id: string;
  w: number;
  h: number;
  big: number;
  /** Cut out by the recipe (alpha): it floats free without a mask. */
  cut?: boolean;
}

const P = (id: string, w: number, h: number, big: number, cut = false): HousePic => ({ id, w, h, big, cut });

export const PICS = {
  saturn: P('saturn', 180, 300, 360),
  poseidon: P('poseidon', 200, 250, 400),
  wpa: P('wpa', 180, 240, 360),
  bessemer: P('bessemer', 210, 263, 420),
  circus: P('circus', 240, 180, 480),
  fishMarket: P('fish-market', 210, 158, 420),
  mariner: P('mariner', 180, 180, 360, true),
  timetable: P('timetable', 210, 262, 420),
  foundryCrane: P('foundry-crane', 210, 210, 420),
  zarya: P('zarya', 220, 165, 440),
  newsstand: P('newsstand', 200, 200, 400),
  castingFloor: P('casting-floor', 190, 253, 380),
  m87: P('m87', 180, 180, 360),
  ingotMold: P('ingot-mold', 180, 180, 360),
  memento: P('memento', 170, 227, 340),
  ingenuity: P('ingenuity', 220, 165, 440),
  tradeCard: P('trade-card', 150, 200, 300),
  parrot: P('parrot', 150, 225, 300, true),
  kremlinClock: P('kremlin-clock', 150, 225, 300, true),
  seashell: P('seashell', 180, 135, 360),
  moon: P('moon', 200, 200, 400, true),
} as const satisfies Record<string, HousePic>;

export type PicKey = keyof typeof PICS;

/** What the collections call each picture: the scrapbook captions. */
export function picCaptions(t: TFunction): Record<PicKey, string> {
  return {
    saturn: t('c-rebar-rutabaga:house.max.capSaturn', { defaultValue: 'A Saturn rocket on the pad, Saturn Apollo Program. NASA, Marshall Space Flight Center' }),
    poseidon: t('c-rebar-rutabaga:house.max.capPoseidon', { defaultValue: 'Gothenburg. Poseidon and the Municipal Theatre. Postcard, Library of Congress' }),
    wpa: t('c-rebar-rutabaga:house.max.capWpa', { defaultValue: 'WPA poster design, a woman holding flowers and wheat. Library of Congress' }),
    bessemer: t('c-rebar-rutabaga:house.max.capBessemer', { defaultValue: 'A Bessemer converter blowing, Republic Steel, Youngstown, Ohio. Alfred T. Palmer, Library of Congress' }),
    circus: t('c-rebar-rutabaga:house.max.capCircus', { defaultValue: 'Circus poster, Omaha, Nebraska. John Vachon, Library of Congress' }),
    fishMarket: t('c-rebar-rutabaga:house.max.capFish', { defaultValue: 'The fishing fleet and fish market, Gothenburg, Sweden. Stereograph, Library of Congress' }),
    mariner: t('c-rebar-rutabaga:house.max.capMariner', { defaultValue: 'Mars on approach, Nix Olympica showing through the dust. Mariner 9, NASA/JPL' }),
    timetable: t('c-rebar-rutabaga:house.max.capTimetable', { defaultValue: 'Consolidated railroad time-tables. Library of Congress' }),
    foundryCrane: t('c-rebar-rutabaga:house.max.capCrane', { defaultValue: 'Looking into a foundry building, the foundry crane inside the large door. Jet Lowe, HAER' }),
    zarya: t('c-rebar-rutabaga:house.max.capZarya', { defaultValue: 'Zarya, the space station’s first module, seen on a spacewalk of STS-88. NASA' }),
    newsstand: t('c-rebar-rutabaga:house.max.capNewsstand', { defaultValue: 'Newsstand, Chicago, Illinois. John Vachon, Library of Congress' }),
    castingFloor: t('c-rebar-rutabaga:house.max.capCasting', { defaultValue: 'Interior, foundry casting floor, Ricks Foundry, Pennsylvania. Jet Lowe, HAER' }),
    m87: t('c-rebar-rutabaga:house.max.capM87', { defaultValue: 'The jet of the galaxy Messier 87, whose black hole was the first one pictured. NASA/JPL-Caltech' }),
    ingotMold: t('c-rebar-rutabaga:house.max.capIngot', { defaultValue: 'An ingot mould at the Youngstown Steel Heritage Museum. Carol M. Highsmith' }),
    memento: t('c-rebar-rutabaga:house.max.capMemento', { defaultValue: 'Advertisement for Memento, Inventions Exhibition, South Kensington, 1885. The Met' }),
    ingenuity: t('c-rebar-rutabaga:house.max.capIngenuity', { defaultValue: 'NASA’s Ingenuity Mars Helicopter before launch. NASA/JPL-Caltech' }),
    tradeCard: t('c-rebar-rutabaga:house.max.capTrade', { defaultValue: 'Trade card, British, 19th century. The Met' }),
    parrot: t('c-rebar-rutabaga:house.max.capParrot', { defaultValue: 'Parrot, carved by Wilhelm Schimmel, 1865–90. The Met' }),
    kremlinClock: t('c-rebar-rutabaga:house.max.capClock', { defaultValue: 'Kremlin Tower Clock, House of Fabergé. Cleveland Museum of Art' }),
    seashell: t('c-rebar-rutabaga:house.max.capShell', { defaultValue: 'Seashell Salt, Gorham Manufacturing Company. Cleveland Museum of Art' }),
    moon: t('c-rebar-rutabaga:house.max.capMoon', { defaultValue: 'A nearly full Moon, photographed from Apollo 8. NASA' }),
  };
}

export type Decade = 'd60' | 'd70' | 'd90' | 'dnow';

/** One dated load's scrapbook: the year's two neighbours, its stub, its decade and its pictures (the first is the one
 * the caption names). */
export interface YearNotes {
  decade: Decade;
  decadeName: string;
  gbg: string;
  world: string;
  stub: string;
  pics: readonly PicKey[];
}

/** The scrapbook of each dated load, in the order of the rail (1963, 1971, 1998, 2019, 2021, 2023, 2025). */
export function yearNotes(t: TFunction): YearNotes[] {
  const sixties = t('c-rebar-rutabaga:house.max.dec60', { defaultValue: 'Sixties. Orange and avocado' });
  const now = t('c-rebar-rutabaga:house.max.decNow', { defaultValue: 'Now. Electric' });
  return [
    {
      decade: 'd60',
      decadeName: sixties,
      gbg: t('c-rebar-rutabaga:house.max.gbg1963', {
        defaultValue: 'Götaverken opens its Arendal yard on Hisingen, where ships are built in sections under a roof. Prime Minister Tage Erlander opens it.',
      }),
      world: t('c-rebar-rutabaga:house.max.world1963', {
        defaultValue: 'On 16 June Valentina Tereshkova rides Vostok 6 into orbit, the first woman in space. She stays up almost three days.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub1963', { defaultValue: 'Slab poured. Crane hung at 6.2 m. Safe load 10 t.' }),
      pics: ['bessemer', 'circus', 'fishMarket'],
    },
    {
      decade: 'd70',
      decadeName: t('c-rebar-rutabaga:house.max.dec70', { defaultValue: 'Seventies. Brown and mustard' }),
      gbg: t('c-rebar-rutabaga:house.max.gbg1971', {
        defaultValue: 'Scandinavium opens for the city’s 350th birthday, an arena that was orange when it was new.',
      }),
      world: t('c-rebar-rutabaga:house.max.world1971', {
        defaultValue: 'On 14 November Mariner 9 goes into orbit round Mars, the first spacecraft to orbit another planet. A dust storm hides the ground for weeks.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub1971', { defaultValue: 'Two shifts. Sixty men. Up to forty tonnes a day.' }),
      pics: ['mariner', 'timetable', 'foundryCrane'],
    },
    {
      decade: 'd90',
      decadeName: t('c-rebar-rutabaga:house.max.dec90', { defaultValue: 'Nineties. Teal and purple' }),
      gbg: t('c-rebar-rutabaga:house.max.gbg1998', {
        defaultValue: 'At the turn of 1998 into 1999 the city counts just over 459,500 people.',
      }),
      world: t('c-rebar-rutabaga:house.max.world1998', {
        defaultValue: 'On 20 November a Proton rocket lifts Zarya from Baikonur, the first module of the International Space Station.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub1998', { defaultValue: 'Last cage out on a Friday. Templates left on the wall, 212.' }),
      pics: ['zarya', 'newsstand', 'castingFloor'],
    },
    {
      decade: 'dnow',
      decadeName: now,
      gbg: t('c-rebar-rutabaga:house.max.gbg2019', {
        defaultValue: 'Göteborg tops the Global Destination Sustainability Index for the fourth year running.',
      }),
      world: t('c-rebar-rutabaga:house.max.world2019', {
        defaultValue: 'On 10 April the Event Horizon Telescope shows the first picture of a black hole, at the heart of the galaxy M87.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub2019', { defaultValue: 'Fourteen months of taking out. One carpet, laid in 2004.' }),
      pics: ['m87', 'ingotMold', 'memento'],
    },
    {
      decade: 'dnow',
      decadeName: now,
      gbg: t('c-rebar-rutabaga:house.max.gbg2021', {
        defaultValue: 'On 4 June the city turns 400, with the party put off to 2023. On 5 September the King opens the new Hisingsbron.',
      }),
      world: t('c-rebar-rutabaga:house.max.world2021', {
        defaultValue: 'On 19 April Ingenuity rises three metres above Jezero crater, the first powered flight on another planet.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub2021', { defaultValue: 'Nine courses. Twenty-two covers. One rutabaga in salt.' }),
      pics: ['ingenuity', 'tradeCard', 'parrot'],
    },
    {
      decade: 'dnow',
      decadeName: now,
      gbg: t('c-rebar-rutabaga:house.max.gbg2023', {
        defaultValue: 'The 400th birthday is held at last, a festival from 2 to 5 June. The 300th was put off by two years too.',
      }),
      world: t('c-rebar-rutabaga:house.max.world2023', {
        defaultValue: 'On 23 August India’s Chandrayaan-3 sets down near the Moon’s south pole, the first landing in that region.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub2023', { defaultValue: 'One star. Twenty-two chairs of steam-bent ash.' }),
      pics: ['kremlinClock', 'seashell'],
    },
    {
      decade: 'dnow',
      decadeName: now,
      gbg: t('c-rebar-rutabaga:house.max.gbg2025', {
        defaultValue: 'Gothia Cup, the youth football tournament first played in 1975, marks fifty years with a record 1,920 teams.',
      }),
      world: t('c-rebar-rutabaga:house.max.world2025', {
        defaultValue: 'On 2 March Firefly’s Blue Ghost lands in Mare Crisium, the first fully successful Moon landing by a private company.',
      }),
      stub: t('c-rebar-rutabaga:house.max.stub2025', { defaultValue: 'Two stars. Chairs unchanged.' }),
      pics: ['moon', 'saturn'],
    },
  ];
}

/** The four kept things' stubs and pictures, in the order of the rail (slab, rail, weighbridge, templates). */
export function keptNotes(t: TFunction): { stub: string; pics: readonly PicKey[] }[] {
  return [
    { stub: t('c-rebar-rutabaga:house.max.stubSlab', { defaultValue: 'Kept since 1963. Swept every night, never sealed.' }), pics: ['castingFloor'] },
    { stub: t('c-rebar-rutabaga:house.max.stubRail', { defaultValue: 'Load-tested 2020. Carries twenty-four bulbs.' }), pics: ['timetable'] },
    { stub: t('c-rebar-rutabaga:house.max.stubBridge', { defaultValue: 'Capacity 20 t. Display covered.' }), pics: ['seashell'] },
    { stub: t('c-rebar-rutabaga:house.max.stubTemplates', { defaultValue: '212 patterns. One for every shape of bar.' }), pics: ['tradeCard'] },
  ];
}

/** The scrapbook pile in the stage's corner: one cut-out lands for each stop of the ride after the first. */
export const PILE: readonly PicKey[] = [
  'wpa', 'bessemer', 'mariner', 'zarya', 'm87', 'ingenuity', 'kremlinClock', 'moon', 'poseidon', 'circus', 'parrot', 'newsstand', 'memento', 'fishMarket',
];
