# Kitchen (`/rebar-rutabaga/kitchen`): where the new lines come from

The kitchen page gained a live pass board and an "on the pass now" line on every docket, a crow-flies distance and a
house story for every supplier, a drawn tool and a note for every station, and twenty captioned pictures. The words
are in `components/rebar-rutabaga/KitchenPage.tsx` and `components/rebar-rutabaga/kitchen-copy.ts`
(`kitchen.max.*`), the numbers in `lib/rebar-rutabaga/kitchen-pass.ts` (tested in
`components/rebar-rutabaga/__tests__/kitchen.max.test.tsx`). Outside-world facts carry their source and the date they
were read (2026-12-17). House facts, internal to the fictional restaurant, are marked **house** and follow
`lib/rebar-rutabaga/*` and `copy.ts`.

## Computed

- The pass board and each docket's line (`passBoard`, `kitchen.max.pass*`, `kitchen.max.board*`): Stockholm wall time
  from `stockholmNow` in `hours.ts`; seatings at 17:30 and 20:45, Wednesday to Saturday, closures and the next service
  day from `hours.ts`. During a seating (its start to start + 170 minutes, `SEATING_MIN`) a docket is "on the pass"
  in the `PLATING_MIN` minutes before its `LEAVES_PASS_MIN` minute, "gone" after it, "due" before; outside service
  every docket names the next seating's clock time. Rendered for the server's time, recomputed on the client every
  30 seconds.
- As the crow flies (`crowKm`, `kitchen.max.colCrow`): great-circle distance by the haversine formula on a sphere of
  6,371.0088 km (`greatCircleKm` in `course-field.ts`), from Verkstadsgatan (57.7089 N, 11.9746 E), rounded to the
  kilometre.
- Alingsås 57.9303 N 12.5334 E: https://en.wikipedia.org/wiki/Alings%C3%A5s, read 2026-12-17.
- Grebbestad 58.6913 N 11.2525 E (for "Hand-lifted, Bohuslän coast"): https://en.wikipedia.org/wiki/Grebbestad, read
  2026-12-17.
- Varberg 57.1056 N 12.2508 E: https://en.wikipedia.org/wiki/Varberg, read 2026-12-17.
- Sarek 67.05 N 17.55 E (its southern edge): https://en.wikipedia.org/wiki/Sarek_National_Park, read 2026-12-17.
- Mellerud 58.700 N 12.467 E, a town in Dalsland, for "Picked in Dalsland": https://en.wikipedia.org/wiki/Mellerud,
  read 2026-12-17. (Dalsland's own centroid, 59.27 N, would lie farther as the crow flies than the 160 km road
  figure in `producers.ts`, so a Dalsland town nearer the road distance stands in.)
- **house**: the points for cod (the fish auction), marrow (the Halland butcher), cloudberries (the middle of
  Norrbotten, location withheld), rye (Västergötland), beer (the brewery) and coffee (the roaster). Each lies inside
  its region and never farther than the road distance in `producers.ts`; they match `COURSE_FIELD` where it names
  the same place.

## Outside world

- "Göteborg’s fish market hall, Feskekôrka, opened on 1 November 1874" (`kitchen.max.market`):
  https://en.wikipedia.org/wiki/Feskek%C3%B4rka, read 2026-12-17. "Our cod still comes through the city’s fish
  auction" is **house**, as `producers.ts` (cod via the Göteborg auction).
- The Bohus Line runs from Göteborg by Uddevalla and Munkedal to Strömstad and opened in stages from 1903 to 1907
  (`kitchen.max.capMunkedal`): https://en.wikipedia.org/wiki/Bohus_Line, read 2026-12-17.
- Willem Claesz Heda, Still Life with Oysters, a Silver Tazza, and Glassware, 1635, The Met:
  https://www.metmuseum.org/art/collection/search/438376, read 2026-12-17.
- Abraham van Beyeren, Still Life with Lobster and Fruit, probably early 1650s, The Met:
  https://www.metmuseum.org/art/collection/search/435663, read 2026-12-17.
- Willem Kalf, Still Life with Fruit, Glassware, and a Wanli Bowl, 1659, The Met:
  https://www.metmuseum.org/art/collection/search/436805, read 2026-12-17.
- Adriaen Coorte, Still Life with Asparagus, 1697, Rijksmuseum SK-A-2099:
  https://commons.wikimedia.org/wiki/File:Stilleven_met_asperges_Rijksmuseum_SK-A-2099.jpeg, read 2026-12-17.
- Pieter Claesz, Still Life with a Turkey Pie, 1627, Rijksmuseum SK-A-4646:
  https://commons.wikimedia.org/wiki/File:Stilleven_met_kalkoenpastei_Rijksmuseum_SK-A-4646.jpeg, read 2026-12-17.
- The lithographed salmon can, an American Can Company advertisement, 1918 (Pacific Fisherman Year Book 1918):
  https://commons.wikimedia.org/wiki/File:FMIB_45027_American_Can_Company_-_Lithographed_Can_saves_labels,_lacquer,_paste_and_reconditioning_eliminated;_no_unnecessary_rehandling.jpeg,
  read 2026-12-17.
- Sea Lion brand red salmon, label of the Yes Bay Canning Co., Alaska:
  https://commons.wikimedia.org/wiki/File:FMIB_44427_Reproduction_of_a_Beautiful_Label_of_the_Yes_Bay_Canning_Co.jpeg,
  read 2026-12-17.
- Nordkyn Sardines, Bergen Canning Co., trademark registered 20 August 1907 (date read from the scan):
  https://www.loc.gov/pictures/item/2026691897/, read 2026-12-17.
- The labelling machine for sardine and herring cans:
  https://commons.wikimedia.org/wiki/File:FMIB_47645_World_Labeler_Improved_for_Sardine_Cans_Pastes_top_labels_on_sardine_or_herring_cans_Will_label_either_wrapped_or_unwrapped_cans.jpeg,
  read 2026-12-17.
- Klindt-Geiger Canning Co. trademark for canned corn, sauerkraut and tomatoes, registered 27 July 1909:
  https://www.loc.gov/pictures/item/2026701722/, read 2026-12-17.
- The semaphore arm, from the 1905 Manual of recommended practice for railway engineering and maintenance of way:
  https://commons.wikimedia.org/wiki/File:Manual_of_recommended_practice_for_railway_engineering_and_maintenance_of_way_(1905)_(14572502487).jpg,
  read 2026-12-17.
- The track panel at Munkedal station (photograph by Tuskönils, CC0, 2013):
  https://commons.wikimedia.org/wiki/File:Switchboard_dispay_at_Munkedal_station,_Bohusbanan,_V%C3%A4stra_G%C3%B6taland_County,_Sweden,_2013.jpg,
  read 2026-12-17.
- The interlocking machine and model board, South Station Tower No. 1, Boston:
  https://www.loc.gov/pictures/item/ma1299.photos.076645p/, read 2026-12-17. "Every lever is a route, like every
  docket is a plate" is the kitchen's comparison (**house**).
- A radish plant, seed and flower, late 18th century, The Met: https://www.metmuseum.org/art/collection/search/456314,
  read 2026-12-17.
- Botanical plate with a flowering eggplant, Chelsea porcelain, about 1755, The Met:
  https://www.metmuseum.org/art/collection/search/707886, read 2026-12-17.
- Brandywine tomato, Johnson and Stokes, Philadelphia, 1890 garden and farm manual:
  https://commons.wikimedia.org/wiki/File:Brandywine_tomato._Johnson_and_Stokes,_Philadelphia,_Pa.,1890_garden_%26_farm_manual.tiff,
  read 2026-12-17.
- Chou Milan de Norvège, Vilmorin-Andrieux, 1883:
  https://commons.wikimedia.org/wiki/File:Chou_Milan_de_Norv%C3%A8ge_Vilmorin-Andrieux_1883.png, read 2026-12-17.
- Katsushika Hokusai, Buddha’s Hand Citron, mid-19th century, The Met:
  https://www.metmuseum.org/art/collection/search/48882, read 2026-12-17.
- Miguel Gamborino, The Cries of Madrid, 1809 to 1817, The Met:
  https://www.metmuseum.org/art/collection/search/856576, read 2026-12-17.
- A Neo-Sumerian clay tablet recording rations of beer, bread, oil and onions for messengers, about 2028 BCE, The
  Met: https://www.metmuseum.org/art/collection/search/327069, read 2026-12-17. "The oldest docket here" is the
  kitchen's joke (**house**).
- Trademarks: Blue Bell, Sea Lion / Yes Bay, Nordkyn and Klindt-Geiger are brands of 1907 to 1918 whose companies
  are long gone; they appear as historical, decorative pictures with a caption naming them, and imply no
  endorsement. No picture shows an identifiable living person.

## House

- **house**: the eleven supplier stories (`kitchen.max.story*`), each labelled "House story" on the page.
- **house**: the six station tools and their notes (`kitchen.max.tool*`). The tools themselves (call bell, cook’s
  knife, slotted spoon, oyster knife, balloon whisk, docket spike) are real kitchen tools, drawn by hand in the page.
- **house**: `PLATING_MIN`, the four minutes a sphere sits on the pass.

## Second pass (owner, 2026-12-17: "way more assets ... never a wall of text")

The page now draws on 68 source pictures (`public/rebar-rutabaga/collage/kitchen/images.recipes.json`, 75 recipes),
each with its row in that folder's `CREDITS.md` (source, author, licence, link, the date taken and every change made).
None carries a caption or a claim in the page's words: they are decoration (`alt=""`, `aria-hidden`), so no new fact
needs a source here. The worlds they come from, so no two neighbours feel alike:

- Flemish, Dutch, Spanish and French kitchen and market painting (Snyders, Sánchez Cotán, Velázquez, Heda,
  Barbieri, Moillon, Manet, an 18th-century French still life of eggs): the grounds.
- Stereographs and press photographs of markets, a fish fleet, a custom house and the Göta canal (Library of
  Congress), and Roger Fenton's Crimean War photograph of Balaklava (Art Institute of Chicago).
- Japanese prints and lacquer: Hiroshige III's Tokyo railway, Hiroshige's mice and watch, Hokusai's turnip, a Kokei
  surimono, and Shibata Zeshin's lacquer as the scan behind two papers.
- American salmon-can labels (walrus, chieftain, anchor, national brands; Library of Congress trademark deposits).
- Silver, porcelain and clocks: a saucepan, kettle, spoon, salt, two oyster plates, a nautilus cup, two clocks, a
  scale, a wineglass and a trumpet (Art Institute of Chicago), as cut-outs and tritones.
- NASA: Earthrise (Apollo 8), Jupiter's bands (inside the LED digits) and Saturn.
- Turner's sea, Rembrandt's shell, Winslow Homer's bass, a Met photograph (Mayer).
- Paper itself: a blank 1880 ledger (Wikimedia Commons, via DPLA), point papers, an English sampler and a European
  textile, toned into the twelve papers behind every field of words.

Colours: the first pass's eight, and six more that clash with them (pink #ff5aa8, mint #7af0c8, tangerine #ff8c1a,
violet #8a3ffc, chartreuse #c8f03c, sky #5ec8ff). Every text pair, on each paper's busiest (darkest, or for light ink
lightest) tone, is in `KITCHEN_PAIRS` in `lib/rebar-rutabaga/kitchen-palette.ts` and held to 4.5:1 by the test.

No words changed and no key was added: the long passages (the service lede, each technique on the prep sheet, the
map legend) are split at their sentences at render time into separate blocks, in the same order, from the same keys.
