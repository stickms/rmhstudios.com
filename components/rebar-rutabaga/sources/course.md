# Course pages: where the field notes come from

The nine course pages (`/rebar-rutabaga/menu/<course>`) gained field notes in the maximalist redesign. The words are
in `components/rebar-rutabaga/course-notes.ts` and `CoursePage.tsx` (`course.max.*`), the data in
`lib/rebar-rutabaga/course-field.ts`. Every outside-world fact is below with its source and the date it was read
(2026-12-17). House facts, internal to the fictional restaurant, are marked **house** and follow `copy.ts`,
`menu.ts` and `producers.ts`.

## Computed

- Distance as the crow flies: great-circle distance by the haversine formula on a sphere of 6,371.0088 km (the IUGG
  mean Earth radius), from Verkstadsgatan (57.7089 N, 11.9746 E, the origin of `sweden-outline.ts`) to the place each
  course names. `greatCircleKm` in `course-field.ts`, tested in `__tests__/course.max.test.tsx`. Places: Alingsås
  57.9303 N 12.5334 E; Varberg 57.1056 N 12.2508 E; Grebbestad, on the Bohuslän coast, 58.6913 N 11.2525 E;
  Sarek 67.05 N 17.55 E (its southern edge); for a province or a house place named only loosely (the middle of
  Västergötland, the Halland butcher, Norrbotten, the fish auction) a point on the bearing in `producers.ts`, inside
  the region, never farther than the kitchen's road distance. Coordinates read from Wikipedia's articles on each
  town and park (https://en.wikipedia.org/wiki/Alingsås, https://en.wikipedia.org/wiki/Varberg,
  https://en.wikipedia.org/wiki/Grebbestad, https://en.wikipedia.org/wiki/Sarek_National_Park), 2026-12-17.
- Bearing and compass point: initial great-circle bearing (`bearingDeg`), named on the sixteen-point compass.
- "In its months now": `seasonNow(months, month)`, the render date's month on the server and the reader's on the
  client.
- Road distance: **house**, the kitchen's own table in `producers.ts`.
- The gravel's beans travelled at least 4,193 km: (57.7089 − 20) degrees × 111.195 km per degree of latitude, to the
  band where cacao grows. "The narrow band of latitudes where cacao is grown (20 degrees north and south of the
  equator)": https://en.wikipedia.org/wiki/Theobroma_cacao, 2026-12-17.
- Title year: Climate Crisis's YEAR axis runs from 1979 (heaviest) to 2050 (thinnest), per the face's own
  description on Google Fonts (https://fonts.google.com/specimen/Climate+Crisis), 2026-12-17. `yearAxis` maps the
  course's weight (400 + 5 per °C) onto it backwards, so hot is heavy.

## Birch Sap Caviar

- Betula pendula, the silver birch; björk in Swedish. https://en.wikipedia.org/wiki/Betula_pendula, 2026-12-17.
- Sap "collected only at the break of winter and spring", "before any green leaves have appeared", "only about a
  month per year". https://en.wikipedia.org/wiki/Birch_sap, 2026-12-17. Eleven days each April: **house** (`copy.ts`).
- Swedish folk medicine took birch sap against scurvy and cholera; Estonians for its vitamins (the folk-use table).
  https://en.wikipedia.org/wiki/Birch_sap, 2026-12-17.
- Oval birch box, ca. 7th–9th century CE, Alanic, wood, birch bark, paint, The Metropolitan Museum of Art, 1999.153.2.
  https://www.metmuseum.org/art/collection/search/327551 (and the Met collection API), 2026-12-17.

## Rye Air, Cultured Butter Gel

- Secale cereale, rye; råg. https://en.wikipedia.org/wiki/Rye, 2026-12-17.
- Winter rye is "planted and begins to grow in autumn"; it survives "snow cover that would kill winter wheat".
  https://en.wikipedia.org/wiki/Rye, 2026-12-17.
- Ergotism from rye carrying Claviceps purpurea, "Saint Anthony's fire" after the monks who treated it, "at least 83
  outbreaks ... particularly in Europe". https://en.wikipedia.org/wiki/Ergotism, 2026-12-17.
- The Harvesters, 1565, Pieter Bruegel the Elder, Netherlandish, oil on oak, The Met, 19.164.
  https://www.metmuseum.org/art/collection/search/435809, 2026-12-17.

## Oyster, Reverse-Spherified

- Ostrea edulis, the European flat oyster; ostron. https://en.wikipedia.org/wiki/Ostrea_edulis, 2026-12-17.
- "It was once assumed that oysters were only safe to eat in months with the letter 'r'". 
  https://en.wikipedia.org/wiki/Oyster, 2026-12-17. October to April: **house** (`copy.ts`).
- Sergius Orata (fl. c. 95 BC) bred oysters on the Lucrine Lake by Baiae, surrounding them with twigs for the young.
  https://en.wikipedia.org/wiki/Sergius_Orata, 2026-12-17.
- Still Life with a Glass and Oysters, ca. 1640, Jan Davidsz de Heem, Dutch, oil on wood, The Met, 71.78.
  https://www.metmuseum.org/art/collection/search/436636, 2026-12-17.

## Rutabaga Sphere, 400 Days

- Brassica napus var. napobrassica, the swede; kålrot. https://en.wikipedia.org/wiki/Rutabaga, 2026-12-17.
- First printed reference by Gaspard Bauhin in 1620, growing wild in Sweden; the Steckrübenwinter, "Turnip Winter",
  of 1916–17. https://en.wikipedia.org/wiki/Rutabaga, 2026-12-17.
- Always a batch ready, 400 days in salt: **house** (`copy.ts`).
- Dish with Turnip, mid-17th century, Japan, porcelain with cobalt blue under transparent glaze (Hizen ware, Arita
  type), The Met, 1975.268.498. https://www.metmuseum.org/art/collection/search/50327, 2026-12-17.

## Cod Collar, Koji, Nitro

- Gadus morhua, the Atlantic cod; torsk. Most populations spawn from January to May.
  https://en.wikipedia.org/wiki/Atlantic_cod, 2026-12-17.
- Stockfish: dried on racks in cold wind, keeps several years, "essential as food for the viking expeditions",
  "most of Norway's trade income from the Viking Age throughout the Medieval period".
  https://en.wikipedia.org/wiki/Stockfish, 2026-12-17.
- Replenishing the Ship's Larder with Codfish off the Newfoundland Coast, 1811–ca. 1813, Pavel Petrovich Svinin,
  Russian, watercolour and gouache on off-white wove paper, The Met, 42.95.1.
  https://www.metmuseum.org/art/collection/search/12747, 2026-12-17.

## Bone Marrow Pearls, Lingonberry

- Vaccinium vitis-idaea, the lingonberry; lingon. Ripens "in late summer to autumn"; vattlingon, whole berries kept in
  water until the next season, also a home remedy against scurvy. https://en.wikipedia.org/wiki/Vaccinium_vitis-idaea,
  2026-12-17. Picked in Dalsland and frozen in September: **house** (`copy.ts`).
- Marrow scoop, 1762–63, William Watkins, silver, The Met, 35.80.119.
  https://www.metmuseum.org/art/collection/search/210295 (the Met collection API), 2026-12-17.

## Reindeer, Juniper Smoke Sphere

- Rangifer tarandus, the reindeer; ren. https://en.wikipedia.org/wiki/Reindeer, 2026-12-17.
- Sámi herders kept reindeer for "transport, milk, and meat". https://en.wikipedia.org/wiki/Reindeer_husbandry,
  2026-12-17. Calves marked in summer with cuts in the ear: Umeå University, Sámi seasons,
  https://www.umu.se/en/contact-us/visit-umea-university/sami-seasons/summer, 2026-12-17.
- Bull slaughter finished before the rut in late September; most of the autumn slaughter in November and December:
  https://www.umu.se/en/contact-us/visit-umea-university/sami-seasons/autumn, 2026-12-17.
- Reindeer, from the Wild Animals of the World series (N25) for Allen & Ginter Cigarettes, 1888, Allen & Ginter,
  American, commercial color lithograph, The Met, 63.350.201.25.35.
  https://www.metmuseum.org/art/collection/search/409881, 2026-12-17.

## Cloudberry, Frozen Reverse

- Rubus chamaemorus, the cloudberry; hjortron. Ripens amber "in early autumn"; on the Finnish 2 euro coin; keeps "in
  its own juice without added sugar, if stored cool". https://en.wikipedia.org/wiki/Rubus_chamaemorus, 2026-12-17.
  The family picks in August: **house** (`copy.ts`).
- Gathering Berries, 1874, Winslow Homer, American, wood engraving, The Cleveland Museum of Art, 1942.1321.
  https://clevelandart.org/art/1942.1321 (the Cleveland open access API), 2026-12-17.

## Gravel

- Theobroma cacao, cacao; kakao. Harvest "is not restricted to one period per year", in many countries at any time of
  year; "a common currency throughout Mesoamerica before the Spanish conquest".
  https://en.wikipedia.org/wiki/Cocoa_bean, 2026-12-17. Counterfeiters "during the Aztec empire":
  https://en.wikipedia.org/wiki/Theobroma_cacao, 2026-12-17.
- Chocolate pot, 1697–98, Isaac Dighton, silver, The Met, 43.108a–c.
  https://www.metmuseum.org/art/collection/search/199382, 2026-12-17.

## The pictures

Each course's world (six or seven pictures plus its museum object) is credited row by row in
`public/rebar-rutabaga/collage/course/<course>/CREDITS.md`, written by `pnpm shelf:build` from that folder's
`images.recipes.json`. The world lines on the page ("Around the pearl: ...") name them from those records.

The second pass (2026-12-17) added fifteen more a course, from the Art Institute of Chicago and The Met open-access
collections (CC0), credited the same way: three large pictures toned into the course's palette for the ground and the
stage (`bg1` to `bg3`), two textile or paper scans laid under the words in greyscale (`paper1`, `paper2`), and ten
objects or prints (cut-outs at 360 px, the rest at 320 and 640). They are decoration (`alt=""`, `aria-hidden`); the
page names no new fact from them, so they need no line above. 201 distinct source pictures across the nine folders.
