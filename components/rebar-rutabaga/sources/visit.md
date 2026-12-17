# Visit (`/rebar-rutabaga/visit`): where the new lines come from

The visit page gained the Västtrafik stops near the door with their lines and walking times, the car parks and the
congestion tax, six landmarks a short walk away, tonight's sunset, a note for each season with the sunset on its
equinox or solstice, and ten captioned pictures. The words are in `components/rebar-rutabaga/VisitPage.tsx` and
`components/rebar-rutabaga/visit-copy.ts` (`visit.max.*`), the numbers in `lib/rebar-rutabaga/visit-way.ts` and
`lib/rebar-rutabaga/visit-sun.ts` (tested in `components/rebar-rutabaga/__tests__/visit.max.test.tsx`). Outside-world
facts carry their source and the date they were read (2026-12-17). House facts, internal to the fictional restaurant,
are marked **house** and follow `lib/rebar-rutabaga/*` and `copy.ts`.

## The address

- The real Verkstadsgatan in Göteborg is a short street at Skeppsbron, Kungshöjd, postcode 411 21 (OpenStreetMap way
  376896898, 57.70435 N 11.95631 E; Nominatim search and reverse lookup,
  https://nominatim.openstreetmap.org/ui/details.html?osmtype=W&osmid=376896898, read 2026-12-17). Every distance
  and walking time on this page is measured from that point (`VISIT_POINT`).
- **house**: number 4, the foundry hall, the weighbridge and the postcode "417 07" in `site.footer.street` are the
  restaurant's own fiction and are left as the rest of the site has them. The site's `HOUSE` point in
  `course-field.ts` (57.7089 N 11.9746 E) is unchanged; it is used by the other pages, not this one.

## Computed

- Straight-line metres (`metresFrom`): great-circle distance by the haversine formula on a sphere of 6,371.0088 km
  (`greatCircleKm` in `course-field.ts`), rounded to ten metres.
- Minutes on foot (`walkMinutes`): the straight line times 1.3 for the street grid, at 80 m a minute (4.8 km/h),
  rounded up, at least one. The page says so (`visit.max.walkNote`).
- Tonight's sunset (`sunsetTonight`, `sunsetOn`): NOAA's solar-position series (equation of time and declination,
  the method published at https://gml.noaa.gov/grad/solcalc/solareqns.PDF) for the sun's centre 0.833° below the horizon at
  `VISIT_POINT`, refined once at the hour found, shown in Stockholm wall time (`stockholmNow`). Checked against
  timeanddate.com for Gothenburg, https://www.timeanddate.com/sun/@2711537?month=12&year=2026, read 2026-12-17:
  17 December 2026 sunset 15:24 (computed 15:25), 21 December 15:26 (computed 15:26). Minutes before the first doors
  are counted from 17:15 (**house**, `DOORS_MIN` in `hours.ts`).
- The season now and each season's turning day (`seasonAt`, `seasonEventAt` in `home-almanac.ts`, already sourced in
  `sources/index.md`); the sunset on that day by the same series: 20 March 2027 18:24, 21 June 2027 22:16,
  23 September 2027 19:11, 22 December 2027 15:26 (computed).
- The sign and the "Stockholm hh:mm" stamp: `statusAt` and `stockholmNow` in `hours.ts` (**house** hours).

## Tram, bus and ferry

- Stenpiren: trams 1 and 11; Domkyrkan: trams 2, 6 and 9; Järntorget: trams 1, 3, 6, 9 and 11. Göteborg tram stop
  pages, updated 16 December 2026: https://gothenburgtram.com/linje-1/stenpiren/,
  https://gothenburgtram.com/linje-2/domkyrkan/, https://gothenburgtram.com/linje-1/jarntorget/, read 2026-12-17.
- Buses X2, X5 and 61 and the river ferries 285, 286 and 287 at Stenpiren, and bus 25 at Domkyrkan: Västtrafik's live
  departures for the door's coordinates, read 2026-12-17 at 04:39 Stockholm time,
  http://vtdep.ltr-data.se/Default.aspx?provider=Vasttrafik&latlon=57.70435%2C11.95631&maxdist=600&uniquetrips=on.
  Lines seen there only once, or only at night, are left off.
- Stop points (OpenStreetMap, read 2026-12-17): Stenpiren 57.70566 N 11.95744 E, Domkyrkan 57.70424 N 11.96369 E,
  Järntorget 57.70013 N 11.95310 E. Computed: Stenpiren 160 m, 3 min; Domkyrkan 440 m, 8 min; Järntorget 510 m,
  9 min.
- "Lines as of December 2026 … check Västtrafik" (`visit.max.check`): lines change at the timetable change (bus X6,
  for one, stopped serving Stenpiren on 13 December 2026, as reported by hurbra.se, read 2026-12-17, and is not listed).

## Coming by car

- Skeppsbron, a pay car park on the quay (OpenStreetMap amenity=parking, fee=yes, 57.70418 N 11.95591 E) and the
  multi-storey on Rosenlundsgatan (OpenStreetMap parking=multi-storey, 57.70142 N 11.95745 E), read 2026-12-17.
  Computed: 30 m, 1 min; 330 m, 6 min.
- **house**: four spaces on the apron, first come (`visit.parkingValue`).
- Congestion tax (`visit.max.tollBody`): Göteborg charges Monday to Friday 06:00 to 18:29; 17:00 to 17:59 costs 16 kr
  and 18:00 to 18:29 costs 9 kr; no charge on Saturdays, Sundays, public holidays, the day before a public holiday,
  or in July. Transportstyrelsen,
  https://www.transportstyrelsen.se/sv/vagtrafik/Trangselskatt/Trangselskatt-i-goteborg/tider-och-belopp-i-goteborg/,
  read 2026-12-17.

## A short walk away

Points from OpenStreetMap, read 2026-12-17; distances computed from the door.

- Stenpiren, 180 m: the stone pier built in 1844 and 1845; the archipelago boats once all left from it; the tram stop
  and ferry terminal opened on 16 August 2015. https://sv.wikipedia.org/wiki/Stenpiren, read 2026-12-17.
- Feskekôrka, 380 m: opened on 1 November 1874. https://en.wikipedia.org/wiki/Feskek%C3%B4rka, read 2026-12-17.
- Göteborgs stadsmuseum, 510 m: in Ostindiska huset, built 1747 to 1762 for the Swedish East India Company.
  https://sv.wikipedia.org/wiki/Ostindiska_huset and https://sv.wikipedia.org/wiki/G%C3%B6teborgs_stadsmuseum, read
  2026-12-17.
- Gustavi domkyrka, 540 m: by Carl Wilhelm Carlberg, consecrated on 21 May 1815.
  https://en.wikipedia.org/wiki/Gothenburg_Cathedral, read 2026-12-17.
- Barken Viking, 1,070 m: a four-masted steel barque built by Burmeister & Wain in Copenhagen in 1906, in Göteborg
  since 1950, now a hotel. https://en.wikipedia.org/wiki/Viking_(barque), read 2026-12-17.
- Lilla Bommen, "the Lipstick", 1,190 m: Ralph Erskine, 86 m, 1989. https://en.wikipedia.org/wiki/Lilla_Bommen_(building)
  and https://en.wikipedia.org/wiki/Lilla_Bommen, read 2026-12-17.

## Seasons

**house**, from `hours.ts` and `copy.ts`: the birch sap's eleven days in April, July and midsummer week shut, oysters
from October, closed 22 December to 7 January. "The river ferries run all winter": the 285 and 286 ran in the live
departures above on 17 December 2026.

## Pictures

Seventy-five pictures from sixty-five sources, every one with its row in
`public/rebar-rutabaga/collage/visit/CREDITS.md` (source, author, licence, link, date, changes) and its recipe in
`images.recipes.json` beside it. Captions say what each captioned picture is, from that record. The worlds:
harbour photochroms and stereographs of Göteborg (Library of Congress); steamship, railway and tourist posters; old
maps (Göteborg in 1755, a Chicago plan, a sea chart); transit ephemera (a Göteborgs Spårvägar ticket, railroad
timetables); Japanese prints (Hiroshige's Tokaido ferries, Kano Sanraku's geese); ornithology (Audubon, a swallow
study, a pipit, a shrike, a duck, a vulture); botany (a poppy, a hydrangea); space photography (NASA: the aurora and
the Earth from the ISS); ballooning (the Hippodrome balloon); tobacco and trade cards; minerals (feldspar,
amethyst); an Egyptian scarab; textiles (a printed handkerchief); ships and lighthouses (the Great Eastern, the
Eddystone, Corbière); landscape paintings; and the papers behind the words, toned from scans of those same pictures.
