/**
 * Rebar & Rutabaga: the words of each course's field notes (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Course"). Written out as literal `t()`
 * calls, one per string, for the same reason as `copy.ts`: the extractor cannot see a computed key. The data they
 * describe (the place, the months, the pictures) is in `lib/rebar-rutabaga/course-field.ts`; every outside-world fact
 * is sourced in `sources/course.md`.
 */
import type { TFunction } from 'i18next';
import type { CourseId } from '@/lib/rebar-rutabaga/course-ids';

export interface CourseNotes {
  /** The Latin name and the plain English one. */
  latin: string;
  /** The Swedish word. */
  local: string;
  /** What the ingredient's months mean. */
  season: string;
  /** The place the distance is measured from. */
  from: string;
  histTitle: string;
  hist: string;
  /** The museum object's caption: title, date, culture or maker, medium, museum. */
  mTitle: string;
  mDate: string;
  mWho: string;
  mMedium: string;
  mMuseum: string;
  /** The pictures of the course's world, named. */
  world: string;
  /** The museum picture's alt text. */
  alt: string;
}

export function courseNotes(id: CourseId, t: TFunction): CourseNotes {
  switch (id) {
    case 'birch-caviar':
      return {
        latin: t('c-rebar-rutabaga:course.max.birch-caviar.latin', { defaultValue: 'Betula pendula, the silver birch' }),
        local: t('c-rebar-rutabaga:course.max.birch-caviar.local', { defaultValue: 'björk' }),
        season: t('c-rebar-rutabaga:course.max.birch-caviar.season', { defaultValue: 'Tapped for eleven days each April, at the break of winter and spring and before the first leaf. A birch gives sap for about a month a year.' }),
        from: t('c-rebar-rutabaga:course.max.birch-caviar.from', { defaultValue: 'Alingsås' }),
        histTitle: t('c-rebar-rutabaga:course.max.birch-caviar.histTitle', { defaultValue: 'Against scurvy' }),
        hist: t('c-rebar-rutabaga:course.max.birch-caviar.hist', { defaultValue: 'Birch sap is an old spring drink across the boreal north. Swedish folk medicine took it against scurvy and cholera, and Estonians drank it for its vitamins.' }),
        mTitle: t('c-rebar-rutabaga:course.max.birch-caviar.mTitle', { defaultValue: 'Oval birch box' }),
        mDate: t('c-rebar-rutabaga:course.max.birch-caviar.mDate', { defaultValue: 'ca. 7th–9th century CE' }),
        mWho: t('c-rebar-rutabaga:course.max.birch-caviar.mWho', { defaultValue: 'Alanic' }),
        mMedium: t('c-rebar-rutabaga:course.max.birch-caviar.mMedium', { defaultValue: 'Wood, birch bark, paint' }),
        mMuseum: t('c-rebar-rutabaga:course.max.birch-caviar.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.birch-caviar.world', { defaultValue: 'Around the pearl: a silver birch from Lindman’s Bilder ur Nordens Flora, a sturgeon on an 1889 cigarette card, a beetle painted by Vincent van der Vinne, Saturn’s aurora from Cassini, a balloon launch on Antarctic ice and a caviar spoon by Omar Ramsden.' }),
        alt: t('c-rebar-rutabaga:course.max.birch-caviar.alt', { defaultValue: 'An oval box of bent birch bark and wood, its seam pinned with a wooden peg' }),
      };
    case 'rye-espuma':
      return {
        latin: t('c-rebar-rutabaga:course.max.rye-espuma.latin', { defaultValue: 'Secale cereale, rye' }),
        local: t('c-rebar-rutabaga:course.max.rye-espuma.local', { defaultValue: 'råg' }),
        season: t('c-rebar-rutabaga:course.max.rye-espuma.season', { defaultValue: 'Winter rye goes into the ground in autumn and stands through snow that would kill winter wheat.' }),
        from: t('c-rebar-rutabaga:course.max.rye-espuma.from', { defaultValue: 'The middle of Västergötland' }),
        histTitle: t('c-rebar-rutabaga:course.max.rye-espuma.histTitle', { defaultValue: 'Saint Anthony’s fire' }),
        hist: t('c-rebar-rutabaga:course.max.rye-espuma.hist', { defaultValue: 'Rye carrying the ergot fungus caused ergotism, the burning sickness named Saint Anthony’s fire after the monks who nursed it. At least 83 outbreaks are documented, most of them in Europe.' }),
        mTitle: t('c-rebar-rutabaga:course.max.rye-espuma.mTitle', { defaultValue: 'The Harvesters' }),
        mDate: t('c-rebar-rutabaga:course.max.rye-espuma.mDate', { defaultValue: '1565' }),
        mWho: t('c-rebar-rutabaga:course.max.rye-espuma.mWho', { defaultValue: 'Pieter Bruegel the Elder, Netherlandish' }),
        mMedium: t('c-rebar-rutabaga:course.max.rye-espuma.mMedium', { defaultValue: 'Oil on oak' }),
        mMuseum: t('c-rebar-rutabaga:course.max.rye-espuma.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.rye-espuma.world', { defaultValue: 'Around the air: Chardin’s Soap Bubbles, a butter churn of 1730, the Trifid Nebula from 2MASS, Rembrandt’s windmill of 1641, a Byzantine bread stamp and Millet’s woman churning butter.' }),
        alt: t('c-rebar-rutabaga:course.max.rye-espuma.alt', { defaultValue: 'A golden field of grain in high summer, half cut, with harvesters resting under a pear tree' }),
      };
    case 'oyster-reverse':
      return {
        latin: t('c-rebar-rutabaga:course.max.oyster-reverse.latin', { defaultValue: 'Ostrea edulis, the European flat oyster' }),
        local: t('c-rebar-rutabaga:course.max.oyster-reverse.local', { defaultValue: 'ostron' }),
        season: t('c-rebar-rutabaga:course.max.oyster-reverse.season', { defaultValue: 'October to April only. The old rule eats oysters only in the months with an R in their name.' }),
        from: t('c-rebar-rutabaga:course.max.oyster-reverse.from', { defaultValue: 'The Bohuslän coast' }),
        histTitle: t('c-rebar-rutabaga:course.max.oyster-reverse.histTitle', { defaultValue: 'Farmed since Rome' }),
        hist: t('c-rebar-rutabaga:course.max.oyster-reverse.hist', { defaultValue: 'Around 95 BC Sergius Orata bred oysters for the Roman market on the Lucrine Lake by Baiae, setting out twigs for the young to cling to.' }),
        mTitle: t('c-rebar-rutabaga:course.max.oyster-reverse.mTitle', { defaultValue: 'Still Life with a Glass and Oysters' }),
        mDate: t('c-rebar-rutabaga:course.max.oyster-reverse.mDate', { defaultValue: 'ca. 1640' }),
        mWho: t('c-rebar-rutabaga:course.max.oyster-reverse.mWho', { defaultValue: 'Jan Davidsz de Heem, Dutch' }),
        mMedium: t('c-rebar-rutabaga:course.max.oyster-reverse.mMedium', { defaultValue: 'Oil on wood' }),
        mMuseum: t('c-rebar-rutabaga:course.max.oyster-reverse.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.oyster-reverse.world', { defaultValue: 'Around the oyster: Hokusai’s Great Wave, a page of Haeckel’s jellyfish, a flat oyster opened for the British Museum’s natural history, a nautilus shell, two lighthouses in section, the Moon’s glint on the Pacific from the space station and an oyster plate of 1881.' }),
        alt: t('c-rebar-rutabaga:course.max.oyster-reverse.alt', { defaultValue: 'A dark still life of oysters on a pewter plate, a tall glass of wine and a peeled lemon' }),
      };
    case 'rutabaga-400':
      return {
        latin: t('c-rebar-rutabaga:course.max.rutabaga-400.latin', { defaultValue: 'Brassica napus var. napobrassica, the swede' }),
        local: t('c-rebar-rutabaga:course.max.rutabaga-400.local', { defaultValue: 'kålrot' }),
        season: t('c-rebar-rutabaga:course.max.rutabaga-400.season', { defaultValue: 'Every batch goes into the salt 400 days before it is served, so one is always ready. In its months all year.' }),
        from: t('c-rebar-rutabaga:course.max.rutabaga-400.from', { defaultValue: 'Varberg' }),
        histTitle: t('c-rebar-rutabaga:course.max.rutabaga-400.histTitle', { defaultValue: 'The swede winter' }),
        hist: t('c-rebar-rutabaga:course.max.rutabaga-400.hist', { defaultValue: 'The first printed mention is Gaspard Bauhin’s in 1620, who found it growing wild in Sweden. In Germany the famine winter of 1916 to 1917 is still called the Steckrübenwinter, the turnip winter.' }),
        mTitle: t('c-rebar-rutabaga:course.max.rutabaga-400.mTitle', { defaultValue: 'Dish with Turnip' }),
        mDate: t('c-rebar-rutabaga:course.max.rutabaga-400.mDate', { defaultValue: 'mid-17th century' }),
        mWho: t('c-rebar-rutabaga:course.max.rutabaga-400.mWho', { defaultValue: 'Japan, Hizen ware, Arita type' }),
        mMedium: t('c-rebar-rutabaga:course.max.rutabaga-400.mMedium', { defaultValue: 'Porcelain with cobalt blue under transparent glaze' }),
        mMuseum: t('c-rebar-rutabaga:course.max.rutabaga-400.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.rutabaga-400.world', { defaultValue: 'Around the sphere: a salt crystal, an astrolabe by Muhammad Zaman of 1654, a recumbent ox netsuke by Kiyozumi, a Mennecy triple salt cellar, a solar flare from the Solar Dynamics Observatory and Kubo Shunman’s calendar of 1795.' }),
        alt: t('c-rebar-rutabaga:course.max.rutabaga-400.alt', { defaultValue: 'A small white porcelain dish painted in cobalt blue with a single turnip and its leaves' }),
      };
    case 'cod-nitro':
      return {
        latin: t('c-rebar-rutabaga:course.max.cod-nitro.latin', { defaultValue: 'Gadus morhua, the Atlantic cod' }),
        local: t('c-rebar-rutabaga:course.max.cod-nitro.local', { defaultValue: 'torsk' }),
        season: t('c-rebar-rutabaga:course.max.cod-nitro.season', { defaultValue: 'Most cod stocks spawn from January to May.' }),
        from: t('c-rebar-rutabaga:course.max.cod-nitro.from', { defaultValue: 'The Göteborg fish auction' }),
        histTitle: t('c-rebar-rutabaga:course.max.cod-nitro.histTitle', { defaultValue: 'Stockfish for the Vikings' }),
        hist: t('c-rebar-rutabaga:course.max.cod-nitro.hist', { defaultValue: 'Cod hung to dry on wooden racks in cold wind keeps for years. It fed the Viking voyages and made most of Norway’s trade income from the Viking Age through the Middle Ages.' }),
        mTitle: t('c-rebar-rutabaga:course.max.cod-nitro.mTitle', { defaultValue: 'Replenishing the Ship’s Larder with Codfish off the Newfoundland Coast' }),
        mDate: t('c-rebar-rutabaga:course.max.cod-nitro.mDate', { defaultValue: '1811–ca. 1813' }),
        mWho: t('c-rebar-rutabaga:course.max.cod-nitro.mWho', { defaultValue: 'Pavel Petrovich Svinin, Russian' }),
        mMedium: t('c-rebar-rutabaga:course.max.cod-nitro.mMedium', { defaultValue: 'Watercolour and gouache on wove paper' }),
        mMuseum: t('c-rebar-rutabaga:course.max.cod-nitro.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.cod-nitro.world', { defaultValue: 'Around the collar: a cod from Gervais and Boulart’s fishes, a codfish cigarette card of 1889, two netsuke fish, one by Jugyoku, a frozen plain on Pluto from New Horizons and a Meissen herring gull.' }),
        alt: t('c-rebar-rutabaga:course.max.cod-nitro.alt', { defaultValue: 'A three-masted ship under sail in a grey sea, its crew hauling cod over the side' }),
      };
    case 'marrow-pearls':
      return {
        latin: t('c-rebar-rutabaga:course.max.marrow-pearls.latin', { defaultValue: 'Vaccinium vitis-idaea, the lingonberry' }),
        local: t('c-rebar-rutabaga:course.max.marrow-pearls.local', { defaultValue: 'lingon' }),
        season: t('c-rebar-rutabaga:course.max.marrow-pearls.season', { defaultValue: 'Lingonberries ripen in late summer and autumn. Ours are picked in Dalsland and frozen in September.' }),
        from: t('c-rebar-rutabaga:course.max.marrow-pearls.from', { defaultValue: 'Halland' }),
        histTitle: t('c-rebar-rutabaga:course.max.marrow-pearls.histTitle', { defaultValue: 'Lingonberries in water' }),
        hist: t('c-rebar-rutabaga:course.max.marrow-pearls.hist', { defaultValue: 'Before sugar was cheap, Swedes kept whole lingonberries in water, vattlingon, until the next season came. It was a home remedy against scurvy too.' }),
        mTitle: t('c-rebar-rutabaga:course.max.marrow-pearls.mTitle', { defaultValue: 'Marrow scoop' }),
        mDate: t('c-rebar-rutabaga:course.max.marrow-pearls.mDate', { defaultValue: '1762–63' }),
        mWho: t('c-rebar-rutabaga:course.max.marrow-pearls.mWho', { defaultValue: 'William Watkins' }),
        mMedium: t('c-rebar-rutabaga:course.max.marrow-pearls.mMedium', { defaultValue: 'Silver' }),
        mMuseum: t('c-rebar-rutabaga:course.max.marrow-pearls.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.marrow-pearls.world', { defaultValue: 'Around the pearls: lingon from Lindman’s flora, two flayed men and their skeletons by Domenico del Barbiere, a Fabergé flower study of lingonberry, an Egyptian bowl of jujube berries from about 1470 BCE, skeletons by Agostino Veneziano and the Curiosity rover drilling rock on Mars.' }),
        alt: t('c-rebar-rutabaga:course.max.marrow-pearls.alt', { defaultValue: 'A long silver scoop with a narrow channel at each end, for drawing marrow out of a bone' }),
      };
    case 'reindeer-smoke':
      return {
        latin: t('c-rebar-rutabaga:course.max.reindeer-smoke.latin', { defaultValue: 'Rangifer tarandus, the reindeer' }),
        local: t('c-rebar-rutabaga:course.max.reindeer-smoke.local', { defaultValue: 'ren' }),
        season: t('c-rebar-rutabaga:course.max.reindeer-smoke.season', { defaultValue: 'Bulls are slaughtered before the rut, by late September, and most of the autumn slaughter falls in November and December.' }),
        from: t('c-rebar-rutabaga:course.max.reindeer-smoke.from', { defaultValue: 'Sarek' }),
        histTitle: t('c-rebar-rutabaga:course.max.reindeer-smoke.histTitle', { defaultValue: 'Milk, meat and the sledge' }),
        hist: t('c-rebar-rutabaga:course.max.reindeer-smoke.hist', { defaultValue: 'Sámi herders kept reindeer for transport, for milk and for meat. Calves are marked in summer with cuts in the ear that name the herder.' }),
        mTitle: t('c-rebar-rutabaga:course.max.reindeer-smoke.mTitle', { defaultValue: 'Reindeer, from the Wild Animals of the World series (N25) for Allen & Ginter Cigarettes' }),
        mDate: t('c-rebar-rutabaga:course.max.reindeer-smoke.mDate', { defaultValue: '1888' }),
        mWho: t('c-rebar-rutabaga:course.max.reindeer-smoke.mWho', { defaultValue: 'Allen & Ginter, American' }),
        mMedium: t('c-rebar-rutabaga:course.max.reindeer-smoke.mMedium', { defaultValue: 'Commercial colour lithograph' }),
        mMuseum: t('c-rebar-rutabaga:course.max.reindeer-smoke.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.reindeer-smoke.world', { defaultValue: 'Around the smoke: a reindeer card of 1890, juniper from Lindman’s flora, William Chappel’s firemen washing their engine, the Eyjafjallajökull ash plume from orbit, a toy sled, a stone Agni, god of fire, and a Japanese fire-flame cooking vessel.' }),
        alt: t('c-rebar-rutabaga:course.max.reindeer-smoke.alt', { defaultValue: 'A cigarette card of a reindeer’s antlered head above a snowy mountain, with a small reindeer below' }),
      };
    case 'cloudberry-frozen':
      return {
        latin: t('c-rebar-rutabaga:course.max.cloudberry-frozen.latin', { defaultValue: 'Rubus chamaemorus, the cloudberry' }),
        local: t('c-rebar-rutabaga:course.max.cloudberry-frozen.local', { defaultValue: 'hjortron' }),
        season: t('c-rebar-rutabaga:course.max.cloudberry-frozen.season', { defaultValue: 'Ripe and amber from late summer into early autumn. Our family picks in August.' }),
        from: t('c-rebar-rutabaga:course.max.cloudberry-frozen.from', { defaultValue: 'Norrbotten' }),
        histTitle: t('c-rebar-rutabaga:course.max.cloudberry-frozen.histTitle', { defaultValue: 'A berry on a coin' }),
        hist: t('c-rebar-rutabaga:course.max.cloudberry-frozen.hist', { defaultValue: 'The cloudberry is on Finland’s 2 euro coin. Kept cool, the berries keep in their own juice with no sugar added.' }),
        mTitle: t('c-rebar-rutabaga:course.max.cloudberry-frozen.mTitle', { defaultValue: 'Gathering Berries' }),
        mDate: t('c-rebar-rutabaga:course.max.cloudberry-frozen.mDate', { defaultValue: '1874' }),
        mWho: t('c-rebar-rutabaga:course.max.cloudberry-frozen.mWho', { defaultValue: 'Winslow Homer, American' }),
        mMedium: t('c-rebar-rutabaga:course.max.cloudberry-frozen.mMedium', { defaultValue: 'Wood engraving' }),
        mMuseum: t('c-rebar-rutabaga:course.max.cloudberry-frozen.mMuseum', { defaultValue: 'The Cleveland Museum of Art' }),
        world: t('c-rebar-rutabaga:course.max.cloudberry-frozen.world', { defaultValue: 'Around the berry: a cloudberry from Lindman’s flora, a snow crystal photographed by Wilson Bentley, the Arctic’s sea ice from NASA, Thule snow goggles of walrus ivory, Léon Cogniet’s sled in the snow and an aurora over the Kennedy Space Center.' }),
        alt: t('c-rebar-rutabaga:course.max.cloudberry-frozen.alt', { defaultValue: 'An engraving of children and women picking berries on a low hill by the sea' }),
      };
    default:
      return {
        latin: t('c-rebar-rutabaga:course.max.gravel.latin', { defaultValue: 'Theobroma cacao, cacao' }),
        local: t('c-rebar-rutabaga:course.max.gravel.local', { defaultValue: 'kakao' }),
        season: t('c-rebar-rutabaga:course.max.gravel.season', { defaultValue: 'Cacao is harvested over several months of the year and, in many countries, at any time of year.' }),
        from: t('c-rebar-rutabaga:course.max.gravel.from', { defaultValue: 'Göteborg, from the bean' }),
        histTitle: t('c-rebar-rutabaga:course.max.gravel.histTitle', { defaultValue: 'Money that grew on trees' }),
        hist: t('c-rebar-rutabaga:course.max.gravel.hist', { defaultValue: 'Cacao beans were a ritual drink and a currency in Mesoamerica before the Spanish conquest. The Aztec empire had counterfeiters of them.' }),
        mTitle: t('c-rebar-rutabaga:course.max.gravel.mTitle', { defaultValue: 'Chocolate pot' }),
        mDate: t('c-rebar-rutabaga:course.max.gravel.mDate', { defaultValue: '1697–98' }),
        mWho: t('c-rebar-rutabaga:course.max.gravel.mWho', { defaultValue: 'Isaac Dighton' }),
        mMedium: t('c-rebar-rutabaga:course.max.gravel.mMedium', { defaultValue: 'Silver' }),
        mMuseum: t('c-rebar-rutabaga:course.max.gravel.mMuseum', { defaultValue: 'The Metropolitan Museum of Art, New York' }),
        world: t('c-rebar-rutabaga:course.max.gravel.world', { defaultValue: 'Around the gravel: aerogel tiles from a Harvard lab, the rock Rocknest 3 on Mars, cacao from Köhler’s Medizinal-Pflanzen, a lump of red jasper, a silver coffee pot, an amethyst sample and a Sèvres service painted with the cacao harvest.' }),
        alt: t('c-rebar-rutabaga:course.max.gravel.alt', { defaultValue: 'A pear-shaped silver chocolate pot with a domed lid, a spout and a dark wooden handle' }),
      };
  }
}
