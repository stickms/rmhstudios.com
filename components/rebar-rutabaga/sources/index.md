# Home (`/rebar-rutabaga`): where the new lines come from

The home page gained an almanac in the margin (tonight, the season, daylight, the Moon, six dates of kålrot), a ticker
of the rutabaga's names, a cousin from the solar system under each of the nine spheres, footnotes 5 to 22 and a
catalogue of the pictures. The words are in `components/rebar-rutabaga/HomePage.tsx` (`home.max.*`), the numbers in
`lib/rebar-rutabaga/home-almanac.ts` (tested in `lib/rebar-rutabaga/__tests__/home-almanac.test.ts`) and
`lib/rebar-rutabaga/hours.ts`. Outside-world facts carry their source and the date they were read (2026-12-17). House
facts, internal to the fictional restaurant, are marked **house** and follow `lib/rebar-rutabaga/*` and `copy.ts`.

## Outside world

### Kålrot, in six dates (`home.max.hist*`) and note 22

- 1578, "Hwit Kåål root", a white cabbage root, in a Swedish text: https://sv.wikipedia.org/wiki/K%C3%A5lrot, read
  2026-12-17.
- 1620, Gaspard Bauhin's first known description, growing wild in Sweden:
  https://en.wikipedia.org/wiki/Rutabaga, read 2026-12-17.
- About 1750, reaches England from Germany as the "Swedish turnip", by John Sinclair's account; 1781, reaches Scotland
  by way of Sweden; "neep" in Scotland, "swede" in England: https://en.wikipedia.org/wiki/Rutabaga, read 2026-12-17.
- 1789, the first known use of "rutabaga" in English, from dialectal Swedish rotabagge:
  https://www.merriam-webster.com/dictionary/rutabaga, read 2026-12-17. Rotabagge as the Västgötska word:
  https://sv.wikipedia.org/wiki/K%C3%A5lrot, read 2026-12-17. Göteborg's article places the city in Västergötland
  (its infobox lists Bohuslän and Halland as well): https://en.wikipedia.org/wiki/Gothenburg, read 2026-12-17.
- 1916 to 1917, the Steckrübenwinter under the Allied blockade: https://en.wikipedia.org/wiki/Rutabaga, read 2026-12-17.
- Almanac lede: Brassica napus, a cross of cabbage and turnip, 38 chromosomes; rotmos (with potato, beside salted pork
  knuckle) in Sweden; lanttulaatikko at Christmas in Finland: https://en.wikipedia.org/wiki/Rutabaga and
  https://sv.wikipedia.org/wiki/K%C3%A5lrot, read 2026-12-17.
- Note 22, the Triangle of U, Woo Jang-choon, 1935: https://en.wikipedia.org/wiki/Rutabaga, read 2026-12-17.

### The ticker (`home.max.ticker`)

- kålrot (Swedish, Norwegian), rotabagge (Västergötland), rabba (Skåne), navet jaune (Québec):
  https://sv.wikipedia.org/wiki/K%C3%A5lrot, read 2026-12-17.
- kålroe (Danish), lanttu (Finnish), Steckrübe (German), swede (England), neep (Scotland), rutabaga (North America):
  https://en.wikipedia.org/wiki/Rutabaga, read 2026-12-17.

### Spherification (notes 9 and 10)

- Documented by Unilever in the 1950s, brought into modern kitchens by the El Bulli team under Ferran and Albert
  Adrià; in direct (basic) spherification the gel keeps setting inward, reverse spheres keep:
  https://en.wikipedia.org/wiki/Spherification, read 2026-12-17.

### The cousins (`home.max.cousin*`, `home.max.body*`, note 12)

Mean radii, doubled to diameters (`BODY_KM` in `home-almanac.ts`):

- Mimas 198.2 km, Enceladus 252.1 km, Titan 2574.76 km, Europa 1560.8 km, Io 1821.49 km, the Moon 1737.4 km,
  Triton 1352.6 km, Charon 606 km: https://ssd.jpl.nasa.gov/sats/phys_par/, read 2026-12-17.
- Earth 6371.0084 km, Jupiter 69911 km, Uranus 25362 km, Pluto 1188.3 km:
  https://ssd.jpl.nasa.gov/planets/phys_par.html, read 2026-12-17.
- Each pair's ratio is checked against the two spheres' diameters in `menu.ts` (within 0.5 %) by
  `home-almanac.test.ts`. The diameters in the text are rounded to the kilometre.

### Daylight, the season and the Moon (notes 19 to 21)

- Season instants: Jean Meeus, Astronomical Algorithms, 2nd ed., chapter 27, table 27.B and the periodic terms of
  table 27.C. Checked against the December 2026 solstice, 21 December 2026 21:50 CET (20:50 UTC), as timeanddate's
  Göteborg table gives it: https://www.timeanddate.com/sun/sweden/gothenburg?month=12&year=2026, read 2026-12-17.
- Daylight: the NOAA solar calculator method (Meeus's equations, 0.833° for refraction and the Sun's upper limb, so a
  zenith of 90.833°), https://gml.noaa.gov/grad/solcalc/calcdetails.html, read 2026-12-17, at Gustaf Adolfs torg,
  57.7072° N, 11.9668° E. Checked against
  Göteborg's December 2026 table, 6 h 34 min on 17 December and 6 h 32 min on 21 December:
  https://www.timeanddate.com/sun/sweden/gothenburg?month=12&year=2026, read 2026-12-17.
- The Moon: mean synodic month 29.530588853 days from the new moon of 6 January 2000, 18:14 UTC (Meeus, chapter 49).
  Checked against the December 2026 phases, new 9 December, first quarter 17 December, full 24 December:
  https://www.timeanddate.com/moon/phases/sweden/gothenburg?year=2026, read 2026-12-17.

### The pictures (`home.max.pic*`, note 18)

Every picture's maker, date, museum and licence is in `public/rebar-rutabaga/collage/index/CREDITS.md`, written by
`pnpm shelf:build` from the museum records (Met Open Access, Cleveland Museum of Art Open Access, Library of Congress,
Wikimedia Commons, NASA). The recipes are in `public/rebar-rutabaga/collage/index/images.recipes.json`.

## Computed

- "Tonight": `tonightAt(now)` in `home-almanac.ts`, built on `statusAt(now)` from `hours.ts` in Stockholm time. The
  page refreshes it once a minute on the client; the server renders the render instant.
- "{{days}} days to {{next}}": Stockholm calendar days between today and the next season instant.
- "{{n}} min more/less than yesterday": today's daylight minus yesterday's, both rounded to the minute.
- True size on the rail (note 11): 96 CSS px per inch / 25.4 mm = 3.78 px per mm (`PX_PER_MM`).

## House

- **house** Two stars, 2023 and 2025, the inspector's note on the chairs (note 5).
- **house** Doors 17:15 and 20:30, seatings 17:30 and 20:45, each two hours and fifty minutes; Wednesday to Saturday;
  Tuesdays private dining; dark Sunday and Monday; shut all July, the week of midsummer and 22 December to 7 January;
  bookings open on the first of each month at 09:00 for the month after next (notes 6, 16, 17; `hours.ts`).
- **house** 1,450 kronor, wine pairing 950, juice pairing 650 (note 7; `copy.ts`).
- **house** The foundry 1963 to 1998, empty twenty-one years, a dining room in 2021 (note 8).
- **house** The hall 31 × 14 m under one crane rail, the oil store below the floor, nine cooks for twenty-two guests
  (notes 13 to 15; `HousePage`, `plan.ts`).
- **house** The hall picture stands in for the restaurant's own hall (`home.max.picHall`).

## The catalogue's captions (second pass)

- Each caption added in the second pass (`home.max.pic*` from `picCelestial` to `picPapers`) gives the maker, title and
  date as the holding museum or archive records them, read 2026-12-17 from the record linked in
  `public/rebar-rutabaga/collage/index/CREDITS.md` (Art Institute of Chicago, The Metropolitan Museum of Art, NASA
  Image and Video Library, Library of Congress). Where a record gave no medium, the caption names none.
- The rutabaga's names in the ticker (`NAMES` in `HomePage.tsx`) are the same ones the first pass took from
  Wikipedia's Rutabaga and Kålrot articles, now one name to an item.
