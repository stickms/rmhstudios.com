# House page: where the scrapbook comes from

The house page (`/rebar-rutabaga/house`) gained, in the maximalist redesign, what else happened in Göteborg and in the
world beside every date on the rail, a scrapbook caption on every load and a ticket stub on every load. The words are
in `components/rebar-rutabaga/house-notes.ts` (`house.max.*`) and `HousePage.tsx`. Every outside-world fact is below
with its source and the date it was read (2026-12-17). House facts, internal to the fictional restaurant, are marked
**house** and follow the loads in `HousePage.tsx` (`house.tl*`, `house.kept*`, `house.then`, `house.now`).

## Göteborg, by year

- 1963. "Götaverken opens its Arendal yard on Hisingen, where ships are built in sections under a roof. Prime Minister
  Tage Erlander opens it." Opened 1963 with indoor sectional building: Göteborgs Stadsmuseum, Arendalsvarvet
  (https://samlingar.goteborgsstadsmuseum.se/carlotta/web/object/404565), Sjöhistoriska museet's yard list
  (https://www.sjohistoriska.se/globalassets/sjohistoriska-museet/pdf/fartyg--batar/varvsforteckning.pdf); opened by
  Tage Erlander: https://www.ilovegoteborg.se/gothenburg-harbour.asp. Read 2026-12-17.
- 1971. "Scandinavium opens for the city's 350th birthday, an arena that was orange when it was new."
  https://sv.wikipedia.org/wiki/Göteborgs_historia ("Det orangefärgade, numera gråfärgade Scandinavium uppfördes till
  Göteborgs 350-årsjubileum år 1971"), https://en.wikipedia.org/wiki/Timeline_of_Gothenburg ("1971 Scandinavium
  arena opens"). Read 2026-12-17.
- 1998. "At the turn of 1998 into 1999 the city counts just over 459,500 people."
  https://sv.wikipedia.org/wiki/Göteborgs_historia ("Nyårsskiftet 1998/1999 hade staden drygt 459 500 invånare").
  Read 2026-12-17.
- 2019. "Göteborg tops the Global Destination Sustainability Index for the fourth year running."
  https://www.amimagazine.global/News/Gothenburg-most-sustainable-meetings-city-for-fourth-year,
  https://conferencematters.nl/en/gothenburg-tops-world-sustainability-rankings-for-fourth-consecutive-year/. Read
  2026-12-17.
- 2021. "On 4 June the city turns 400, with the party put off to 2023. On 5 September the King opens the new
  Hisingsbron." Charter of 4 June 1621 and the postponement:
  https://en.wikipedia.org/wiki/Gothenburg_quadricentennial_jubilee; the bridge:
  https://www.kungahuset.se/english/archive/news/2021-09-05-the-king-opens-the-hisingsbron-bridge-in-gothenburg. Read
  2026-12-17.
- 2023. "The 400th birthday is held at last, a festival from 2 to 5 June. The 300th was put off by two years too."
  https://www.goteborg.com/en/guides/gothenburgs-anniversary-celebration-2023 (festival 2 to 5 June),
  https://press.visitsweden.com/2022-11-10-12-Reasons-to-Visit-Gothenburg-in-2023-For-Its-400th-Anniversary-Celebration
  ("the celebrations had to be postponed for two years" in 1921). Read 2026-12-17.
- 2025. "Gothia Cup, the youth football tournament first played in 1975, marks fifty years with a record 1,920 teams."
  https://press.gothiacup.se/posts/pressreleases/gothia-cup-50-years-a-jubilee-edition-bigger,
  https://gothiacup.se/en/about-us. Read 2026-12-17.

## The world, by year

- 1963. "On 16 June Valentina Tereshkova rides Vostok 6 into orbit, the first woman in space. She stays up almost
  three days." https://en.wikipedia.org/wiki/Vostok_6 (launched 16 June 1963, flight of 2 days 22 hours 50 minutes).
  Read 2026-12-17.
- 1971. "On 14 November Mariner 9 goes into orbit round Mars, the first spacecraft to orbit another planet. A dust storm
  hides the ground for weeks." https://en.wikipedia.org/wiki/Mariner_9. Read 2026-12-17.
- 1998. "On 20 November a Proton rocket lifts Zarya from Baikonur, the first module of the International Space
  Station." https://en.wikipedia.org/wiki/Zarya_(ISS_module). Read 2026-12-17.
- 2019. "On 10 April the Event Horizon Telescope shows the first picture of a black hole, at the heart of the galaxy
  M87." https://en.wikipedia.org/wiki/Event_Horizon_Telescope. Read 2026-12-17.
- 2021. "On 19 April Ingenuity rises three metres above Jezero crater, the first powered flight on another planet."
  https://en.wikipedia.org/wiki/Ingenuity_(helicopter). Read 2026-12-17.
- 2023. "On 23 August India's Chandrayaan-3 sets down near the Moon's south pole, the first landing in that region."
  https://en.wikipedia.org/wiki/Chandrayaan-3. Read 2026-12-17.
- 2025. "On 2 March Firefly's Blue Ghost lands in Mare Crisium, the first fully successful Moon landing by a private
  company." https://en.wikipedia.org/wiki/Blue_Ghost_Mission_1 ("the first commercial company to complete a fully
  successful soft landing on the Moon"). Read 2026-12-17.

## Scrapbook captions

Each caption names the picture pinned beside the load as its collection names it; source, author, licence and link
are in `public/rebar-rutabaga/collage/house/CREDITS.md`. The two halls and the three plate photographs are the house
page's existing pictures, credited in `public/images/rebar-rutabaga/CREDITS.md`.

## Ticket stubs (house)

- **house** "Slab poured. Crane hung at 6.2 m. Safe load 10 t." Follows `house.tl1963` and `house.keptRailBody`.
- **house** "Two shifts. Sixty men. Up to forty tonnes a day." Follows `house.tl1971` and `house.then`.
- **house** "Last cage out on a Friday. Templates left on the wall, 212." Follows `house.tl1998` and `house.keptTemplates`.
- **house** "Fourteen months of taking out. One carpet, laid in 2004." Follows `house.tl2019`.
- **house** "Nine courses. Twenty-two covers. One rutabaga in salt." Follows `house.tl2021`.
- **house** "One star. Twenty-two chairs of steam-bent ash." Follows `house.tl2023` and `house.now`.
- **house** "Two stars. Chairs unchanged." Follows `house.tl2025`.
- **house** "Kept since 1963. Swept every night, never sealed." Invented; consistent with `house.keptFloorBody`.
- **house** "Load-tested 2020. Carries twenty-four bulbs." Follows `house.keptRailBody` and `house.now`.
- **house** "Capacity 20 t. Display covered." Follows `house.keptBridgeBody`.
- **house** "212 patterns. One for every shape of bar." Follows `house.keptTemplatesBody`.

## Decade palettes

The decade names on the rail ("Sixties. Orange and avocado", "Seventies. Brown and mustard", "Nineties. Teal and
purple", "Now. Electric") name the page's own palettes, not a claim about the period.
