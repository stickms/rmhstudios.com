# Rooms: where the new lines come from

Each room card gained a constellation, its acoustics, its seats, the light at seven tonight and a line of history; a
slab under the plan gives the sun's height over Göteborg at 19:00. The words are in
`components/rebar-rutabaga/RoomsPage.tsx` and `components/rebar-rutabaga/rooms-copy.ts` (`rooms.max.*`), the numbers in
`lib/rebar-rutabaga/rooms-sky.ts`, tested in `lib/rebar-rutabaga/__tests__/rooms-sky.test.ts`. Outside-world facts carry
their source and the date they were read (2026-12-17). House facts, internal to the fictional restaurant, are marked
**house** and follow `lib/rebar-rutabaga/*`, `copy.ts` and `sources/house.md`.

## Outside world

- "Libra, the scales": Latin for weighing scales. https://en.wikipedia.org/wiki/Libra_(constellation), read 2026-12-17.
- "β Librae", Zubeneschamali, the brightest star in Libra, declination −09° 22′ 58″.
  https://en.wikipedia.org/wiki/Beta_Librae, read 2026-12-17.
- "Fornax, the furnace. Lacaille first called it the chemical furnace": Lacaille named it le Fourneau Chymique in 1756.
  https://en.wikipedia.org/wiki/Fornax, read 2026-12-17.
- "α Fornacis", Dalim, the brightest star in Fornax, declination −28° 59′ 15″.
  https://en.wikipedia.org/wiki/Alpha_Fornacis, read 2026-12-17.
- "Aquarius, the water-carrier, pouring from a jar". https://en.wikipedia.org/wiki/Aquarius_(constellation), read
  2026-12-17.
- "β Aquarii", Sadalsuud, the brightest star in Aquarius, declination −05° 34′ 16″.
  https://en.wikipedia.org/wiki/Beta_Aquarii, read 2026-12-17.
- "Norma, the set square and rule, one of Lacaille's draughtsman's tools": Lacaille, 1751 to 1752, l'Équerre et la
  Règle. https://en.wikipedia.org/wiki/Norma_(constellation), read 2026-12-17.
- "γ² Normae", the brightest star in Norma, declination −50° 09′ 20″. https://en.wikipedia.org/wiki/Gamma2_Normae, read
  2026-12-17.
- Göteborg at 57.7072 N, 11.9668 E: the coordinates `home-almanac.ts` already uses (sources/index.md).
- Captions: Urania's Mirror, engraved by Sidney Hall, London, 1824. https://en.wikipedia.org/wiki/Urania%27s_Mirror,
  read 2026-12-17. The pattern shop elevation: Historic American Buildings Survey, Lutzenberger Foundry, New Iberia,
  Louisiana. https://www.loc.gov/item/la0516/, read 2026-12-17. Every picture's own source and licence is in
  `public/rebar-rutabaga/collage/rooms/CREDITS.md`.

## Computed

- "At seven tonight the sun is 26.4° below the horizon over Göteborg" (the number changes daily): the sun's altitude at
  19:00 Stockholm time, by NOAA's General Solar Position equations (fractional year, equation of time, declination, hour
  angle). https://gml.noaa.gov/grad/solcalc/solareqns.PDF, read 2026-12-17. `sunAltitude`, `sevenPm` and `sevenPmAt`.
  Cross-checked against the NOAA spreadsheet method (Meeus): within 0.1° on 17 Dec, 21 Jun and 21 Dec 2026. Rendered on
  the server for the request's date and refreshed on the client every ten minutes.
- The light band ("full night", "civil twilight" and so on): the standard thresholds, 0°, −6°, −12° and −18°, plus "a
  low sun" below 6°. https://en.wikipedia.org/wiki/Twilight, read 2026-12-17. `lightFor`.
- The midsummer and midwinter marks on the sun chart (21.4° above, 26.2° below): the same function on 21 June and 21
  December of the current year.
- "β Librae climbs to 22.9° over Göteborg", "α Fornacis 3.3°", "β Aquarii 26.7°", "γ² Normae stays 17.9° below": the
  upper culmination, 90° − |latitude − declination|. `highestAltitude`.
- The constellation drawings use approximate right ascensions and declinations of their main stars, for the picture
  only; nothing printed is read from them.

## House

- **house** The constellations for the rooms (weighbridge Libra, hall Fornax, bath Aquarius, pattern shop Norma) and the
  reason given for each.
- **house** Seats. "22 chairs at 6 steel tables, seating 4, 4, 3, 4, 4, and 3." from `HALL_SEATS` in `dining.ts`; "One
  5.4 m steel table for …" from `SHOP_TABLE` and `DINING.patterns`.
- **house** Acoustics: the hall's wool felt in the roof trusses follows `copy.ts` ("Wool felt baffles in the roof
  trusses"); the weighbridge's hard lobby, the bath behind glass and the pattern shop's 212 templates follow
  `sources/house.md` ("Templates left on the wall, 212").
- **house** Light: twenty-four bulbs at nine per cent follows `plan.ts` and `copy.ts`; one candle per table and per two
  guests are this page's.
- **house** History: 1963 (the hall and the weighbridge slab), 1971 (two shifts, sixty men), 1998 (last cage, templates
  stayed), 2021 (opening, twenty-two seats, the bath moved behind glass) follow `sources/house.md` and `copy.ts`. The
  weighbridge reading to ten kilograms and its covered display are this page's.

## Second pass: pictures and split lines

- The page draws 71 treated pictures from 67 distinct sources (`images.recipes.json`), each credited with its source,
  author, licence, link and changes in `public/rebar-rutabaga/collage/rooms/CREDITS.md`. They come from more than ten
  unrelated worlds: star atlases and NASA sky images; American industrial survey photographs (HABS, HAER, Library of
  Congress); geological sections and mineralogy plates; Renaissance and Swedish maps; Japanese woodblock prints; Mamluk,
  Ottoman and Islamic metalwork and calligraphy; European textiles and samplers; scientific instruments (astrolabe,
  armillary, balance, steelyard, sundial); nineteenth-century painting and etching (haystacks, moonrise, nocturne); type
  specimens; botanical prints; and everyday objects (clogs, candlesticks, lanterns, mirrors).
- Paper scans behind text (`p-*.webp`) are grayscale crops of the ledger, textile and bridge-deck sources above. Their
  darkest pixel is 191/255; `ROOMS_PAPER_MIN` in `RoomsPage.tsx` holds that value and `rooms.max.test.tsx` checks 4.5:1
  for each text and field pair with the field multiplied by it.
- No new facts. The four room descriptions were split, keeping their words and order, into `rooms.max.bridgeBodyA`/`B`,
  `rooms.max.hallBodyA`/`B`, `rooms.max.bathBodyA`/`B` and `rooms.max.patternsBodyA`/`B`, so no block runs past 45
  words.
