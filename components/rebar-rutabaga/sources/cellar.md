# Cellar (`/rebar-rutabaga/cellar`): where the new lines come from

The cellar gained a layer of Göteborg's ground at each depth (`cellar.max.stratum.*`), a grape, a soil, the juice's
fruit and a note on every rack (`cellar.max.rack.*`), each rack's own depth and temperature, the water table, the
1,400 bottles counted by region, and captions for the pictures. The words are in
`components/rebar-rutabaga/cellar-copy.ts`, the numbers in `lib/rebar-rutabaga/cellar-strata.ts` (tested in
`lib/rebar-rutabaga/__tests__/cellar-strata.test.ts`). Outside-world facts carry their source and the date they were
read (2026-12-17). House facts, internal to the fictional restaurant, are marked **house** and follow
`lib/rebar-rutabaga/*` and `copy.ts`.

## Outside world

### The ground under Göteborg (the layer cards)

Main source: SGU-rapport 2021:31, "Göteborgsområdets berggrund, jordarter och geologiska utveckling" (Geological
Survey of Sweden, 2022), https://resource.sgu.se/dokument/publikation/sgurapport/sgurapport202131rapport/s2131-rapport.pdf,
read 2026-12-17. From it:

- Fill: "In 1622 a landslide silted up the new Stora Hamnkanalen" (the city was founded in 1621; the canal had to be
  dug again). Göteborg founded 1621: https://en.wikipedia.org/wiki/Gothenburg, read 2026-12-17.
- Weathered crust: near the surface the lime has weathered out of the clay; lower down the same clay keeps its calcium
  carbonate.
- Glacial clay: the ice left the Göteborg area between about 16,000 and 14,500 years ago; the clay settled in an arctic
  sea over the next 3,000 years or so; in the Göta älv valley it is 50 to 100 metres thick.
- Younger (postglacial) clay holds shells of warmer-water animals, oyster among them (`cellar.max.shells`).
- The highest shoreline after the ice lies 90 to 100 metres above today's sea level here; the land still rises, about
  2 mm a year (`cellar.max.shoreline`).
- Quick clay: salt washed out of a marine clay leaves it quick; Göteborg's clays reach a sensitivity above 100 in
  places; the 1977 Tuve landslide killed eight people and destroyed 65 homes.
- Bedrock: gneiss and granite 900 to 1,600 million years old, folded in two collisions of continents about 1,550 and
  1,050 million years ago; the Göta älv runs along a great fault, the Göta älv zone.
- Water: wooden piles under older buildings rot (soft-rot fungi) when the groundwater drops; a building site is often
  allowed to lower the groundwater round it by no more than 30 cm. University of Gothenburg news, 2022-06-20,
  https://www.gu.se/en/news/a-small-lowering-of-the-groundwater-level-can-destroy-house-foundations, read 2026-12-17.

### The racks (grape, soil, fruit)

- Mosel: Riesling on blue Devonian slate: https://en.wikipedia.org/wiki/Mosel_(wine_region), read 2026-12-17.
- Jura: Savagnin on grey marl: https://en.wikipedia.org/wiki/Jura_wine, read 2026-12-17.
- Chablis: Chardonnay on Kimmeridgian limestone and clay full of fossil oyster shells:
  https://en.wikipedia.org/wiki/Chablis_wine, read 2026-12-17.
- Mittelburgenland: Blaufränkisch on heavy loam and clay: https://magazin.wein.plus/ (Mittelburgenland DAC entry)
  and https://www.wine-searcher.com/regions-mittelburgenland, read 2026-12-17.
- Northern Rhône: Syrah, the only red grape allowed there, on granite (Hermitage):
  https://en.wikipedia.org/wiki/Rh%C3%B4ne_wine and https://www.wineanorak.com/ (Hermitage), read 2026-12-17. The
  granite claim rests on wine-trade press; it is the standard description of the hill.
- Sea buckthorn, Hippophae rhamnoides, grows on coastal sand and gravel:
  https://en.wikipedia.org/wiki/Hippophae_rhamnoides, read 2026-12-17.
- Lingonberry, Vaccinium vitis-idaea; silver birch, Betula pendula; coffee, Coffea arabica; rutabaga, Brassica napus:
  the Latin names as in the Wikipedia article of each plant, read 2026-12-17.

### The deep (`cellar.max.deepBody`)

- Three in four animals seen in the water off California (Monterey Bay), from the surface to 4,000 m, make light:
  Martini, S. and Haddock, S. H. D. (2017), "Quantification of bioluminescence from the surface to the deep sea
  demonstrates its predominance as an ecological trait", Scientific Reports 7, 45750,
  https://doi.org/10.1038/srep45750, read 2026-12-17.

### Captions

- Haeckel's Kunstformen der Natur appeared 1899 to 1904: https://en.wikipedia.org/wiki/Kunstformen_der_Natur.
- Ammonites died out 66 million years ago, trilobites at the end of the Permian, about 252 million years ago:
  https://en.wikipedia.org/wiki/Ammonoidea, https://en.wikipedia.org/wiki/Trilobite, read 2026-12-17.
- Every other caption names its picture as its museum record does (title, maker, date); the records are linked in
  `public/rebar-rutabaga/collage/cellar/CREDITS.md`.

## House

- **house** The hall's slab is 0.0 m; the racks run from 0.4 m to 2.0 m, 0.2 m apart; the water table stands at
  2.4 m; the oil store is 3.2 m down. The air is 19 °C at the slab and 11 °C in the store, linear in between
  (`readingAt`, `tempAtDepth`). The depths of the layers under this hall (fill to 0.4 m, crust to 1.2 m, clay to the
  water) are the hall's own; the order is SGU's.
- **house** The store is a watertight concrete pit, which is why it holds eleven degrees and never floods.
- **house** The 1,400 bottles by region (Mosel 260, Loire 240, Jura 220, Chablis 200, northern Rhône 180, Burgenland
  90, Champagne 70, Skåne and Gotland 40, everywhere else 100), summing to 1,400.
- **house** The rack notes, the birch stand's till north of Alingsås, the Västergötland barley, the coffee roaster's
  volcanic loam.

## Pictures

69 treated files from 65 source pictures, each listed with its source, licence and treatment in
`public/rebar-rutabaga/collage/cellar/CREDITS.md` (written by `pnpm shelf:build` from `images.recipes.json`). NASA
pictures and the CC BY 2.0 photograph of Caulophryne (D. Shale) owe a credit, which that file carries.
