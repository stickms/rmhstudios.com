# RMH Fashion: design document (redesign, 2026-12-07)

Scope: `/rmh-fashion` and everything under it. Owner files: `app/routes/rmh-fashion.tsx`, `app/routes/rmh-fashion/**`,
`components/rmhfashion/**`, `lib/fashion/**`. Chunks 1 and 2 are built: every page of the site now has its own identity.

> **Superseded in part (2026-12-07):** the site now has one scheme, in
> [2026-12-07-fashion-site-scheme.md](2026-12-07-fashion-site-scheme.md). Where this file gives a page its own ground,
> palette or display face, that file wins; the page concepts below still hold.

## Decisions folded in (programme and face registry, 2026-12-07)

These override anything below that disagrees.

- **Faces.** Index Instrument Serif (400 and italic); collections plan Tenor Sans (capitals at 0.18em); collection albums
  Prata; maison Yeseva One; lookbook Archivo (condensed, wdth 62-75, wght 700-900); atelier Rufina; appointments Urbanist;
  studio Lustria; chrome and the status page Italiana; body Newsreader; mono DM Mono. Great Vibes survives for ONE use,
  the founder's signature on the maison. Inter and site-wide script faces are gone as page faces.
- **Metaphors.** Appointments is three analogue salon clocks and a slots table, not a departures board (the split-flap
  belongs to Ladder). Atelier chalk marks are SVG strokes, not a handwriting face.
- **Chunk 1 (built 2026-12-07, branch `pi/fashion-1`).** Chrome (sticky nav, tissue-paper menu, care-label footer, route
  stitch, status pages), the scene-palette mechanism (`data-scene` on `.rmhf-root`, groups `--p-bg --p-ink --p-muted
  --p-accent --p-on-accent --p-line`), the index, the collections plan, the four album sheets and the maison. The
  lookbook, atelier, appointments and studio kept the old silk and gilt styling until chunk 2.
- **Index spot.** The runway spot always shows real imagery or drawn garments on first paint (a Heideloff plate or the
  wardrobe's own SVG plates), never an empty stage, and the beam has pointer, touch, scroll-sweep, focus-parking and
  reduced-motion (no beam, plate fully lit) paths.
- **Fixed dyes.** Garment dyes are fixed light values (`--rmhfash-swatch-*` on `.rmhf-root`); only the page palette
  changes by scene.

- **Chunk 2 (built 2026-12-07, branch `pi/fashion-2`).** The lookbook (Archivo, four contact-sheet rolls and a loupe),
  the atelier (Rufina, a cutting mat with chalk marks drawn as SVG strokes through one grain filter and pencil on the
  paper), appointments (Urbanist, three analogue salon clocks, the week's hours as a table, a paper form), and the studio
  (Lustria, the unchanged 3D fitting room in a dark viewport with dimension lines, a read-out strip and a hanger rail of
  looks). The `legacy` scene, the gilt and rocaille ornaments, the GSAP motion tier and `rmh-fashion.css` are gone; the
  house sheet now carries the base resets. Decisions that differ from section 4 below:
  - **Plate.** `FashionPlate` is a couture croquis (nine heads, contrapposto, ink hair, no face, tapered limbs, washes on
    paper with a pooled edge and a shared bleed filter), the figure on the index, albums, lookbook and atelier. It exports
    `plateGeometry` and `plateTransform` so the atelier's marks are placed from the body, not typed in.
  - **Appointments.** Clocks, not a departures board: each dial is set to its salon's own wall time (`salonClock` in
    `lib/fashion/salons.ts`, `Intl` with the IANA zone). Server HTML stands the hands at opening time and says the hours in
    words; after mount the hands sweep once to the real time and the card says open or closed as a glyph and a word,
    re-read twice a minute and not while the tab is hidden. The table is days by salons (not salons by days) so it fits at
    390px without scrolling. The date field is checked against the salon's open days (`opensOnDate`).
  - **Studio.** The dimension lines are an SVG laid over the stage, placed by `figureSpan` (`lib/fashion/framing.ts`, the
    camera's own constants) from the optional `onMeasure` prop of `FashionStudio`, which is read-only. The stage is a light
    cyclorama inside the dark viewport: navy denim and every dye read against it, and the cyan lines carry dark ink on a cyan
    halo (9.7:1). The stage sticks beside the long wardrobe from 1024px.
  - **Atelier.** Where scripts run and motion is allowed (CSS `@media (scripting: enabled)` and `prefers-reduced-motion:
    no-preference`), a split screen with a sticky worksheet; otherwise six inline worksheets, complete, with no flash.

## Chunk 2 references (Awwwards MCP, SR1)

Searched with `search_sites` and `get_site_details` on 2026-12-07 (the Awwwards server timed out in this session's tool
list, so the same index was reached through its command-line client); ideas and measurements only, no code or assets taken.
The index is thin on these subjects, so each reference below says only what it gave.

- **Lookbook**: Atelier Meridian (https://atelier-meridian-site.webflow.io, nominee, a digital exhibition space for a
  gallery): took the habit of showing works as a hung sequence with a plain caption line, which the numbered roll echoes.
  Left its layout and type.
- **Atelier**: Atelier Meridian again for restraint (one ground, one accent, serif titles); the cutting-mat chalk is from
  the mat itself (a 20px grid with a 100px bold line), measured from a self-healing mat, not from a site.
- **Appointments**: TEDxAmsterdam, The Human Clock (http://thehumanclock.org, Honorable Mention, 2014): took the idea of
  many clocks as the page's one picture, each owned by someone. Left its photography and interaction. The poster yellow
  ground is from Swiss timetable posters.
- **Studio**: Generative 3D-Configurator (https://vargov.design, nominee): took the pairing of a live model with a printed
  specification beside it, which the read-out strip (height, layers, outer layer in mm) echoes. Left its engine and exports.

## Chunk 1 references (Awwwards MCP, SR1)

Searched with `search_sites` and `get_site_details` on 2026-12-07; ideas and measurements only, no code or assets taken.

- **Index**: The Fold (https://thefold.news, Awwwards nominee, WebGL newspaper that "arrives folded"): took the idea of a
  page whose first image is a staged object that settles into place, which the spot and beam mimic in CSS. Left its WebGL.
- **Plan**: Museum of Science and Industry (https://www.msimanchester.org.uk/, typography tag): took the habit of numbered
  wayfinding markers over a map. Left its layout and type.
- **Album**: Pixxxel (https://www.awwwards.com/sites/pixxxel, nominee, a feed opened one set at a time): took one-set-per-
  screen pacing for the sticky plate beside its ladder. Left its pixel effects.
- **Maison**: The Fold again for the newspaper-as-object, and premotio (https://premotio.com/, Site of the Day) for how a
  small control (a preset) changes a whole composition, which the dye fan echoes in miniature. Left both sites' code and art.
- **Chrome and status**: The Fold's 404 treatment as a reminder that an error page can be an object, behind the dropped-
  stitch drawing.

## 0. What is there now, and what repeats

Inventory (public URLs from `urls.txt`, plus app states that are not in the sitemap):

| Route                                                                                | Component                       | Notes                                                                                                                             |
| ------------------------------------------------------------------------------------ | ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `/rmh-fashion`                                                                       | `HomePage`                      | pink curtain hero, pinned scenes, drum of collections, CTA                                                                        |
| `/rmh-fashion/maison`                                                                | `MaisonPage`                    | three rules, house in numbers, Hall of Mirrors lining, dye book (12 dyes), rooms of the house                                     |
| `/rmh-fashion/collections`                                                           | `CollectionsPage`               | four collections, "Fly through the galleries" (`Flythrough`), the défilé (`Runway`), all 16 looks                                 |
| `/rmh-fashion/collections/$id` (`galerie-des-glaces`, `petit-trianon`, `fetes-de-nuit`, `orangerie`) | `CollectionPage` | story, 4 looks as flip plates (layers innermost first, mm), "Dress this look in 3D", next collection. `beforeLoad` 404s unknown ids |
| `/rmh-fashion/lookbook`                                                              | `LookbookPage`                  | salon-hung 16 looks, "four silks", try-it-on / book links                                                                          |
| `/rmh-fashion/atelier`                                                               | `AtelierPage`                   | six steps (`PinnedScenes`), notions tray (`MomentumField`, drag and throw), roles, "what the studio refuses to do"                  |
| `/rmh-fashion/appointments`                                                          | `AppointmentsPage`              | `?salon=galerie|trianon|orangerie`; three fictional salons; form validates and confirms on the page, sends nothing                  |
| `/rmh-fashion/studio`                                                                | `StudioPage` + `FashionStudio`  | `?look=<id>`; lazy three.js stage (`FashionStage`, `fashion-scene.ts`), wardrobe, dyes, figure sliders, poke, undo, look presets   |
| not found / error (not in sitemap)                                                   | `StatusPage` via `Layout`       | "This page was never cut." / "A dropped stitch."                                                                                   |
| Shared chrome                                                                        | `shared.tsx`, `Layout.tsx`      | `Nav`, `MenuOverlay`, `Footer`, `PageWipe` (silk curtain), `Cta`, `FLink`, `PageHero`                                              |

Contact sheets (1280 and 390) of every template, one instance per param route (Glaces and Fêtes de nuit), are in
`/tmp/claude-0/s/499345330735/scratchpad/shots/fashion/base/` (`sheet1280.png`, `sheet390.png`, plus one PNG per page and
width). The tool's own tiling failed on Node 22, so the sheets were tiled with Pillow from its per-page captures.

What repeats from page to page, and so has to go:

- Every interior page opens with the same mirror arch, the same gilt rocaille corners, the same bow and the same
  Italiana-over-Great-Vibes title stack. At thumbnail size Atelier, Appointments, Collections, Lookbook, Maison, Studio and
  both collection pages are the same picture with different words.
- One pink-and-gilt palette, one gilt-frame component (`GiltFrame`) wrapping the salons, the studio, the 404 and the house
  rule, one drop-cap "kicker / title / script / lede" rhythm.
- The only per-page variety is the middle of the page. Layout grammar is "centred arch, then stacked sections" everywhere.

The brief's test: on a contact sheet at thumbnail size no two pages are mistakable, and with the nav hidden each is still
itself.

## 1. The brand thread (what stays shared, and why)

RMH Fashion's service is one idea: a garment is a list of the body parts it covers plus a thickness in millimetres
(`lib/fashion/garments.ts`, `offset`), and the clothes follow the figure. That idea is the thread: **the house sews each
page to the next with one running stitch.** A visitor knows they are still in the maison because of five things only, all
chrome:

1. **Wordmark.** "RMH Fashion" in Italiana with the existing RF monogram, the one place Italiana is guaranteed on every
   page. (Italiana stays the house's face; it is loaded and preloaded already, so this costs nothing new.)
2. **The stitch.** A running-stitch rule (`border-block-end: 2px dashed`, 7px dash, 5px gap, or an SVG path with
   `stroke-dasharray` where it must animate) in the current page's accent colour. It sits under the nav, above the footer,
   and is drawn left to right (right to left in `dir="rtl"`) as the route-change transition, replacing the pink `PageWipe`
   curtain. One element, a few hundred bytes, GPU-free.
3. **The woven label nav.** The nav is a sewn-in label: wordmark left, five destinations in DM Mono capitals at 12px/44px
   targets, a "Book a fitting" link as the one filled control. The bar takes the page's ink and ground
   (`var(--p-ink)`, `var(--p-bg)`), so it dissolves into each page instead of being a pink bar over all of them.
4. **The menu overlay = pattern pieces.** On phones, MENU opens a sheet of tissue-paper grey (`#E9E5DE`, ink `#1B1A17`:
   14.9:1) with the five destinations laid out as outlined pattern pieces with notches, a grain-line arrow, and the
   destination's own accent colour as the piece's fill hatch, so each one previews the page it opens. They are real links
   in a list, in the same order as the nav, plus the four collections and Appointments as smaller pieces.
5. **The care-label footer.** A cream wash-care label (`#F4EFE0`, ink `#1B1A17`) sewn on with the stitch: collections list,
   house links, the "every look on this site is dressed in your browser" line, and five small care-symbol-style SVG marks
   we draw ourselves as decoration (aria-hidden). Same on every page, in the page's accent only for its stitch.
6. **The 404 and error pages** ("This page was never cut." and "A dropped stitch."): the nav and footer around a
   single drawn line: the stitch runs across the screen, stops, and a needle SVG hangs from its end by a thread. Palette:
   chrome grey `#E9E5DE`, ink `#1B1A17`, accent `#B0300E` (5.1:1 on the grey). Actions: "See the collections" (primary) and
   "Return to the maison".

**Scoped palette mechanism.** `Layout.tsx` reads the leaf route with `useRouterState({ select })` and writes
`data-scene="index|plan|album-glaces|album-trianon|album-nuit|album-orangerie|lookbook|maison|atelier|board|studio|status"`
on `.rmhf-root`. `rmh-fashion.css` defines one variable group per scene (`--p-bg --p-ink --p-muted --p-accent --p-line
--p-on-accent`, plus per-page extras), and `@theme inline` is not needed because the site uses plain CSS. This renders in
server HTML, so there is no flash. All scenes are independent of Day and Night (as today), which the design says out loud:
this is a fashion house with a room per page. The site-wide `--site-*` tokens are not used except inside the studio's
app controls, which are re-pointed (existing mechanism) to the studio scene.

**Fonts (site level).** Keep Italiana (wordmark) and Newsreader (body: variable, kept for continuity, readable at 18px
with 1.62 line height) and DM Mono (site face, already shipped). **Drop Great Vibes** entirely (script accents were what made
every page alike). Per-page display faces are listed in each section; each is a Fontsource OFL face self-hosted in
`app/fonts/vendor/@fontsource/<name>/` with `LICENSE` text beside it, added to `app/fonts/rmh-fashion.css` through
`scripts/gen-self-hosted-fonts.ts`, `font-display: optional` for display faces, only the Latin subset, and each face
**loaded only by the route that uses it** (a per-route `links` entry; the layout route keeps just Italiana, Newsreader
and DM Mono). Checked against `app/fonts/*.css`: Instrument Serif, Tenor Sans, Gloock, Big Shoulders Display, Abril Fatface
and Caveat are not used by any other venture site. Inter (variable) is already vendored in
`@fontsource-variable/inter` for the reader's font catalogue and is reused (shared deliberately, not a new asset).

## 2. References (SR1)

Site as a whole:

- Dover Street Market, https://www.doverstreetmarket.com: took the idea that one house holds rooms with entirely different
  identities, tied together by a quiet frame (here: wordmark, stitch, label). Left everything visual and its photography.
- Alexander McQueen: Savage Beauty, The Met, 2011, https://www.metmuseum.org/exhibitions/listings/2011/alexander-mcqueen-savage-beauty:
  took the staging of couture as scenes, each gallery lit and coloured as its own world, one spot on the object. Left the
  galleries' contents and any picture.
- Janet Arnold, "Patterns of Fashion" (the scaled pattern diagrams on grids), https://en.wikipedia.org/wiki/Janet_Arnold:
  took the idea that a garment is described by its construction (numbers on a diagram) rather than by a photograph, which is
  this house's actual thesis. Left the diagrams (in copyright).
- Issey Miyake, https://www.isseymiyake.com: took the restraint of presenting the garment with one idea per page and a
  mathematical clarity around pleats. Left its layouts, type and pictures.

Per template:

- **Index**: the Savage Beauty gallery (above) and film title cards (Saul Bass's title sequences,
  https://en.wikipedia.org/wiki/Saul_Bass): took the lights-down room where a single hard spot decides what exists, and
  title type at poster scale. Left the sequences' imagery.
- **Collections (plan)**: the plan of the Gardens of Versailles (Wikipedia overview with plan,
  https://en.wikipedia.org/wiki/Gardens_of_Versailles) and the château's own visitor map
  (https://en.chateauversailles.fr): took the orthogonal axis (palace, parterre, Grand Canal as a cross) and the habit of
  numbering rooms on a plan. Left the actual survey drawings and map art.
- **Collection (album)**: the Costume Parisien and Journal des Dames et des Modes fashion-plate tradition, as held by the
  Met (https://www.metmuseum.org/art/collection/search?q=fashion+plate): took one figure per sheet with the engraved
  caption beneath, and the habit of printing a caption plate number. Left the plates themselves except those listed as
  assets.
- **Lookbook**: Magnum Photos contact sheets (https://www.magnumphotos.com/theory-and-practice/): took the frame-numbered
  strip, the grease-pencil mark on the chosen frame and the loupe, not the photographs.
- **Maison**: the Financial Times (https://www.ft.com) as an object (salmon paper, black type, a fat-face headline over
  small justified columns) and The Gentlewoman (https://thegentlewoman.co.uk) for generous editorial numerals in the margin.
  Left their type, grids and copy.
- **Atelier**: Janet Arnold's grids (above) and the self-healing cutting mat: took the cm grid with bold 5cm lines and the
  chalk-on-cloth annotation. Left the pattern drawings themselves.
- **Appointments**: the split-flap departure board (Solari, https://en.wikipedia.org/wiki/Split-flap_display) and Swiss
  timetable posters: took a board that spells out a state in fixed-width cells, flipping letter by letter, on a yellow
  poster ground. Left every brand's logos and any real timetable.
- **Studio**: the Blender 3D viewport dimension and measure overlays
  (https://docs.blender.org/manual/en/latest/): took the thin dimension lines with arrowheads, the labelled axis and the
  bottom-up "stats" strip around a model. Left Blender's UI.

## 3. Assets (shelf, licence read at the item)

New folder `public/rmh-fashion/` with one `CREDITS.md` (columns: File, Source, Author, Licence, Link, Taken, Changes). All
images converted to AVIF/WebP at the sizes below through `pnpm images:variants`. No hot-linking.

| File (under `public/rmh-fashion/`) | Source and item                                                                                                                                                          | Licence             | Used by                                    | Budget     |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------- | ------------------------------------------ | ---------- |
| `plates/glaces.webp`               | The Met Open Access, "Fashion plate", Nicolaus Heideloff, 1795, object 137686 (https://www.metmuseum.org/art/collection/search/137686), two figures seen front and back  | CC0 (Open Access)   | collection album Glaces; collections plan  | 900px, 55KB |
| `plates/trianon.webp`              | The Met, "Fashion plate", Heideloff, 1795, object 137683 (white spotted muslin dress on lawn)                                                                             | CC0                 | album Trianon; plan                        | 55KB       |
| `plates/nuit.webp`                 | The Met, "Fashion plate", Heideloff, 1800, object 137699 (red and black over white)                                                                                       | CC0                 | album Nuit; plan                           | 55KB       |
| `plates/orangerie.webp`            | The Met, "Fashion plate", Heideloff, 1799, object 137695 (muff, winter dress)                                                                                             | CC0                 | album Orangerie; plan                      | 55KB       |
| `specimen/robe-francaise.webp`     | The Met, "Robe à la française", 1760-70, object 159498 (Costume Institute cut-out photograph on neutral ground)                                                          | CC0                 | Maison "the ancestor" specimen             | 700px, 45KB |
| `silk/glaces.webp` `silk/trianon.webp` `silk/nuit.webp` `silk/orangerie.webp` | ambientCG materials Fabric082A (white smooth), Fabric066 (sage linen), Fabric022 (navy), Fabric040 (rust), colour maps cropped to 512px | CC0-1.0 (ambientCG) | Lookbook "four silks" swatch strips; album tints | 4 x 28KB   |

Total new imagery about 330KB, loaded per route, never in the entry. Fonts (all OFL-1.1, Latin subset woff2, text beside
the files): Instrument Serif 400 and 400 italic (~30KB), Tenor Sans 400 (~15KB), Gloock 400 (~20KB), Big Shoulders Display
variable subset (~35KB), Abril Fatface 400 (~25KB), Caveat variable subset (~30KB). Each loads on one route.

Rules for the Met rows in the record: no Met marks, no implied endorsement (the shelf's note). The Met's own
`metmuseum.org` object URL is the record's link; the Heideloff credit line ("Gift of Mr. L. Douglas Pollard, 1971") is copied
in the Taken column. Record the date the licence was read (2026-12-07; the Open Access API returned `isPublicDomain: true`
for every object above) and what was changed (crop, resize, convert, and for plates a multiply-blend tint in CSS only).
Re-read each licence at the item's page on the day of the commit (SR5). Do not take the Met's "web-large" files from any
non-Open-Access object (Poiret, Lanvin items in the same search are `isPublicDomain: false` and are not used).

Everything else is built: SVG (plan, ruler, stitch, ladder, board), CSS (loupe, masks, grids), three.js (existing studio
stage only), GSAP (ScrollTrigger, already in the route chunk), Web Audio is not used.

## 4. Page templates

Common rules for every page below: a still, complete path under `prefers-reduced-motion` and Motion Still (loops stop
off-screen and in hidden tabs, nothing is hidden by default that motion would reveal, pins and scrubs become native
scroll); every string through `t('key', { defaultValue })` in `c-rmhfashion` with new keys where wording changes, then
`pnpm i18n:extract`; logical CSS properties only; 44px targets; focus ring `outline: 2px solid var(--p-ink); outline-offset:
2px` plus a 2px inner ring in `--p-bg` so it holds on every ground; no state by colour alone; each page keeps its own
`head()` with `buildMeta`, `buildCanonical`, and OG card.

### 4.1 Index, `/rmh-fashion`: "Lights down"

- **Concept.** A runway show in which the only things that exist are what the spot touches: the house's idea, shown as
  three looks in the dark.
- **Layout grammar.** Poster / full-bleed scenes: four 100svh scenes on a snap-less vertical reel (house rule; layering
  as distance; the four collections as four spotted looks; the fitting invitation). Text hangs off a single hard left
  edge at a huge scale; no centred hero, no cards.
- **Palette** (scene `index`): ground `#170B14` aubergine; ink `#F5EBDD` (16.27:1); muted `#C9B8B0` (10.02:1); gilt `#E2BC6E`
  (10.65:1, accent and the stitch); spot `#FFF6E3`. Gilt button text `#170B14` on gilt 10.65:1.
- **Typography.** Instrument Serif (400/400 italic) for display at `clamp(88px, 21vw, 340px)` line-height 0.82,
  letter-spacing -0.03em, lowercase for the house rule ("cut from the body outward.") with the word "outward" in italic.
  Body in Newsreader 18/1.62 on the aubergine; labels DM Mono 12px capitals at 0.12em. The wordmark stays Italiana.
- **Signature element: the spotlight.** The scene is dark; three of the sixteen looks (one per scroll position) stand as
  `FashionPlate` SVGs (existing, drawn from `COLLECTIONS` rows) 70vh tall. A CSS `mask-image: radial-gradient(circle
  at var(--sx) var(--sy), #000 0, #000 14vmin, transparent 28vmin)` over a `#FFF6E3` overlay with `mix-blend-mode:
  multiply` lights only the part of the plate under the beam; the figures are drawn in their dyes from the swatch
  variables. The beam follows the pointer on desktop (a `pointermove` handler writing two CSS variables inside one rAF
  that stops 300ms after the last move), follows the finger on touch, and with no pointer sweeps once per scene as scroll
  progress (a ScrollTrigger scrub on a single variable). Keyboard: the plates are focusable buttons; focusing one parks the
  beam on it. Data: `COLLECTIONS[i].looks[0]` for the three plates (Galerie des Glaces, Fêtes de nuit, Orangerie) and
  `thickness = offset` of the outermost garment printed beside each plate as "46 mm off the skin".
- **Motion + still path.** Beam sweep, a 600ms stitch draw between scenes. Still path (reduced motion, no JS, Still):
  the overlay is removed so all plates are lit evenly, scenes stack as ordinary full sections. No loop; the rAF is event
  driven. No WebGL anywhere on this page (cost: ~6KB JS in the route chunk, GSAP shared, frame time under 2ms on the mask
  repaint; `will-change: mask-position` is not used, the mask is repainted by variable change on a layer of 70vh by 40vw).
- **Assets.** Instrument Serif (Fontsource, OFL-1.1, record row in `CREDITS.md` of the fonts folder or the font vendor
  record). No pictures: the plates are the house's own drawings. Optionally the Heideloff Trianon plate small in scene 2
  as a "1795" counterpoint (already in the table above).
- **Must keep.** Hero statement and sub-statement, both CTAs ("See the collections", "Enter the studio"), the layering
  "second rule" content with the mm counter (`{{mm}} mm`), the house rule, the four-collection drum content (now the three
  spots plus a plain text index of all four with links), the studio teaser stats (garments, dyes, figure height range),
  the "Your fitting awaits" block with "Book a fitting" and "Meet the maison".
- **Param variation.** None (single route).

### 4.2 Collections index, `/rmh-fashion/collections`: "The plan"

- **Concept.** The four collections are four places on the plan of a palace and its gardens, and you read the season by
  walking the axis.
- **Layout grammar.** Map-first: an orthogonal site plan fills the viewport width; a legend rail (numbers 1-4 with name,
  season, motto) sits beside it at 1280px and under it at 390px.
- **Palette** (scene `plan`): vellum `#EBE0C6`; ink `#1D2F4A` prussian (10.28:1); muted `#4A5A70` (5.36:1); vermilion
  `#A8321F` (5.10:1 on vellum; vermilion marks that carry a label also carry the numeral so colour is never the state).
- **Typography.** Tenor Sans 400 for engraved plan lettering, capitals at 0.18em, 13 to 40px; DM Mono for coordinates and
  seasons; Newsreader for the ledes. Plan titles ("Four rooms of a palace") in Tenor Sans 11vw, one line, hairline
  underline; no script anywhere.
- **Signature element: the walkable plan.** An inline SVG (about 5KB, hand-built) of a stylised axis: the palace
  block at the west (Hall of Mirrors drawn as a long hall with 17 small arches counted by tick marks), a parterre grid, the
  Grand Canal as a cross to the east, the Orangerie as a curved wall below the south parterre, the Petit Trianon as a small
  square in the north-west park. Four numbered markers sit at these places. Scrolling drives a `stroke-dashoffset` on a
  dashed vermilion walking path through 1, 2, 3, 4 (Glaces, Trianon, Fêtes de nuit, Orangerie in the calendar order
  Resort, Spring-Summer, Autumn-Winter, Winter is already their order in the data: the reading order stays the data
  order). Hovering or focusing a marker lifts its Heideloff plate (assets, 160px) out of the plan as a pinned thumbnail
  with the season and motto; Enter opens `/rmh-fashion/collections/$id`. Data: `COLLECTION_IDS`, season and motto from
  `copy.ts`.
- **Motion + still path.** The path draws once as the section enters (scrubbed, no loop). Still: the full path is drawn,
  all four captions are shown beside the markers. The "Fly through the galleries" control stays: it launches the existing
  `Flythrough` effect in a dialog, restyled in the plan's palette, with a still list of the four collections as its
  fallback.
- **The défilé and "All sixteen looks".** A strip under the plan: sixteen small look plates in a horizontal scroll-snap
  row (native scroller, arrow keys), numbered 01-16, each linking to `/rmh-fashion/collections/$id#<look-id>`. No pin.
- **Assets.** Tenor Sans; the four Heideloff plates as thumbnails; the plan itself is original SVG drawn for the project
  (record row: "original, drawn for the project").
- **Must keep.** Four collections with names and mottos, "Open the collection" links, Fly through the galleries, the défilé
  and the sixteen-look list, link back to the studio.
- **Param variation.** n/a (index of the param route).

### 4.3 Collection, `/rmh-fashion/collections/$id`: "The album sheet" (four instances)

- **Concept.** Each collection is a printed fashion-plate album: one look per sheet with its plate number, and the cross
  section of the clothes laid out as a thickness ladder.
- **Layout grammar.** Catalogue sheet / spread: a two-column spread (plate left, technical sheet right) per look, looks
  stacked as full-height sheets with a sticky plate number; story as a two-column justified column before the first sheet.
  Differs from the plan (map) and the lookbook (grid) by being a sequence of spreads.
- **Palette**: four scoped variable groups, one per instance, all with `--p-bg --p-ink --p-accent --p-line`:
  - `album-glaces`: `#E8EEF2` silver-sky, ink `#17283A` (12.81:1), accent `#2F5E86` (5.85:1), gilt `#7A5A12` (5.44:1).
  - `album-trianon`: `#EFE9D8` linen, ink `#2A3220` (10.99:1), moss `#4A5E2A` (5.92:1), rose `#9A4350` (5.26:1).
  - `album-nuit`: `#1A1230` plum night, ink `#F1E8D8` (14.73:1), gold `#E0B85C` (9.53:1), muted `#B7ABD0` (8.31:1).
  - `album-orangerie`: `#E7C48E` ochre, ink `#3A2210` (8.96:1), accent `#7A3414` (5.45:1).
- **Typography.** Gloock 400 for the sheet's look name (64 to 120px, line-height 0.95, sentence case) and the plate
  numerals set huge (22vw, outlined with `-webkit-text-stroke: 1px var(--p-accent)`, transparent fill, decorative and
  aria-hidden); captions in Newsreader italic 15px; garments in DM Mono 12px.
- **Signature element: the thickness ladder.** For each look an SVG ruler 0 to the outermost layer in mm (data: for each
  `WornItem`, `getGarment(id).offset * 1000`). Layers are horizontal bars stacked from the skin, each bar's width its offset,
  filled with its dye (`--rmhfash-swatch-*`), labelled "{{garment}} in {{dye}}, {{mm}} mm". Row hover or focus highlights the
  garment on the plate (a CSS outline on the matching plate group id from `FashionPlate`). This replaces the flip-the-plate
  interaction with something a screen reader also gets as a real table (`<table>` with caption "Worn, innermost first"),
  and the SVG is the drawing of that table. A "Dress this look in 3D" link goes to `/rmh-fashion/studio?look=<id>`.
- **Per-instance variation.**
  - Galerie des Glaces: mirror layout. The plate sits in the centre and its CSS-mirrored twin (`scale: -1 1`, 38% opacity)
    flanks it on the ladder side; the ancestor Heideloff 1795 "front and back" print sits at the story. The sheet order is
    symmetric about the axis. Seventeen tick marks on the ladder's rule (the 17 arches).
  - Petit Trianon: linen ruled-ledger ground (CSS `repeating-linear-gradient` lines in `--p-line`), plates unframed on
    the page, a rose ribbon rule; the ancestor print (1795 lawn dress) at the head of the story.
  - Fêtes de nuit: dark ground, ladder drawn as gold line art (stroke only), the only instance where the plate carries a
    CSS "firework" star-field of 24 gold points whose twinkle is a one-shot staggered fade on entry, not a loop.
  - Orangerie: ochre ground, the ladder is scaled so 55mm fills the column: this instance shows the thickest stack
    first, and the "eight pieces at once" look draws all eight bars, a heavier stroke and 3D-ish offset shadow in CSS.
- **Motion + still path.** Sheets slide in 24px with the stitch drawing under each look name; ladder bars grow from the
  skin on entry (one-shot). Still: everything visible, bars at full width.
- **Assets.** Gloock (OFL); the instance's Heideloff plate (table in 3) and its ambientCG silk as a 40px swatch in the
  header (CC0); the plates and silks are already in the shared table.
- **Must keep.** The story (two paragraphs per collection), four looks with name, note, garments with dye and mm, figure
  height and outermost layer, "Dress this look in 3D", "Next collection", "All sixteen looks", `#look-id` hashes, 404 for an
  unknown id.

### 4.4 Lookbook, `/rmh-fashion/lookbook`: "The light table"

- **Concept.** Sixteen looks as developed transparencies on a light table, with a loupe to read the clothes' layers.
- **Layout grammar.** Contact-sheet grid: four strips of four 4:5 frames with sprocket edges and frame numbers (01 to 16),
  on a pale backlit ground; at 390px two columns.
- **Palette** (scene `lookbook`): light table `#E6ECEE`; acetate black `#0E1012` (frames, 15.98:1 with the ground); frame
  text `#E6ECEE` on black 15.98:1; frame numerals `#F0A070` on black 9.05:1; safelight `#B0300E` on the ground 5.37:1
  (grease-pencil marks and links).
- **Typography.** Big Shoulders Display 800 (variable subset) for frame numerals and the page title ("Contact sheet",
  sentence case, 20vw, tight), DM Mono for the edge print ("RMH 400TX 12A"), Newsreader for notes.
- **Signature element: the loupe.** A 180px circular lens (CSS `clip-path: circle()` on a second layer) follows the pointer
  over the frames and shows the same plate at 2.2x with the layers' mm labels drawn on it (data:
  `look.worn` with `offset`). Built as two stacked layers per frame (the plate; the annotated x-ray) and one absolutely
  positioned lens element that moves via CSS variables in one rAF. Arrow keys move the lens between frames; Enter opens the
  look in its collection; Space marks a frame with a red grease-pencil ring (state: ring plus "Marked" label, not colour
  alone), stored only in component state. Still path: the loupe is off, each frame shows its caption and mm labels under it.
- **Four silks.** A row of four fabric swatches mounted as transparencies at the top (the four ambientCG textures, each
  cropped to a 4:3 frame, caption "The silk of {{name}}"), linking to each collection.
- **Motion.** The sheet "develops" in: frames fade from black to their plate in a 40ms stagger, once, on entry. No loops.
- **Assets.** Big Shoulders Display; ambientCG silks (CC0); the plates are the house's own FashionPlate drawings.
- **Must keep.** All sixteen looks with links to their collection and `?look=` studio links, four silks, "Try it on",
  "Book a fitting", "Enter the studio".
- **Param variation.** n/a.

### 4.5 Maison, `/rmh-fashion/maison`: "The house paper"

- **Concept.** The house's charter and ledger, printed as a broadsheet on salmon paper.
- **Layout grammar.** Editorial long-read: a masthead rule, a fat-face headline across six columns, then three numbered
  rules as 3-column justified text with a large numeral in the margin, then a ledger of figures, then the dye book. No arch,
  no centred title.
- **Palette** (scene `maison`): salmon paper `#F2D4C0`; ink `#1A1210` (13.14:1); oxblood `#6E1B26` (8.09:1); muted
  `#5A3F37` (6.79:1).
- **Typography.** Abril Fatface for the headline ("A house with three rules.", 11vw, line-height 0.9) and the numerals;
  Newsreader 17/1.55 justified with hyphenation (`hyphens: auto`, `text-align: justify` only at 1280px) in three columns; DM
  Mono for the ledger. Rules between columns 1px ink.
- **Signature element: the dye book fan.** The twelve house dyes as a fan deck: twelve narrow vertical swatches (CSS
  `transform: rotate()` around a shared pivot, `--i` per swatch) that fan open from a closed deck as the section enters
  and when a dye is hovered or focused it rises, shows its name and its hex printed in DM Mono, and the lining line "rose
  silk with a gold damask, and beneath it a celadon silk lining" is shown by flipping that swatch to its second colour (the
  Hall of Mirrors lining is real: every outer layer has a second colour underneath, from `wardrobe.ts` data). Built from
  `SWATCHES` (`lib/fashion/palette.ts`) and the `--rmhfash-swatch-*` variables, plain CSS plus a roving tabindex; each dye
  is a button with `aria-pressed`. Still: deck open, names under every swatch in a wrapped grid.
- **Ancestor specimen.** One cut-out photograph of a 1760-70 robe à la française (Met, CC0), captioned "The ancestor: a
  robe whose bodice is also a list of parts", beside the "one place holds one thing" rule.
- **Motion.** Fan opens once; columns fade in in sequence; no pin, no scrub. Still path as above.
- **Assets.** Abril Fatface (OFL); Met object 159498 (CC0).
- **Must keep.** Three rules with full text, the numbers (garments, dyes, places on the body, collections, looks, controls)
  now counted from `GARMENTS.length`, `SWATCHES.length` etc., Hall of Mirrors lining text, the twelve dyes, the rooms of the
  house (Atelier, Studio, Lookbook, Appointments) as links, "See the collections".

### 4.6 Atelier, `/rmh-fashion/atelier`: "The cutting mat"

- **Concept.** The studio's six gestures drawn in chalk on a cutting mat: a figure is measured, covered, thickened, lofted,
  placed and dyed in front of you.
- **Layout grammar.** Split-screen with a sticky instrument: the left half is a pinned SVG worksheet (the figure as
  line drawing on a cm grid); the right half scrolls the six steps as numbered chalk notes. At 390px the worksheet is a
  sticky 42svh strip on top and the steps scroll under it.
- **Palette** (scene `atelier`): mat green `#1F4B39`; ink `#EEF4EF` (8.86:1); chalk `#F4DE6A` (7.30:1); muted `#B8D2C4`
  (6.15:1); grid lines `#EEF4EF` at 22% opacity as decoration only (the step numbers and labels carry the content).
- **Typography.** Caveat (600, variable subset) for step titles and chalk annotations, 44 to 72px at line-height 1; DM Mono
  for measurements; Newsreader 17px for the step text. Page title "From a body to a garment" handwritten at 9vw.
- **Signature element: the worksheet.** One inline SVG whose six states are group toggles driven by a single scroll
  progress value: (1) the bare figure outline with a tape-measure rule (175 cm, build and taper marks at the middle);
  (2) the body parts a shirt, trousers and shoes cover tinted as bands; (3) the jumper outside the shirt with a
  dimension line showing the difference in thickness; (4) the coat lofted to the knee (an offset path, `getGarment('coat')
  .offset`); (5) the parka on, coat off, a dashed ghost where it was; (6) the same outfit in rose, sky and bone swapped
  by a segmented control (real buttons). Data: `DEFAULT_FIGURE`, `FIGURE_LIMITS`, `getGarment(...)`, `dye()` and `wear()`
  from `wardrobe.ts` to compute the shown numbers, so the mm in chalk are the real ones. Steps change on
  `IntersectionObserver` entries (no scrub needed), with a progress tick on the left edge.
- **Notions tray** (kept, restyled): the existing `MomentumField` (drag and throw) in a tin tray drawn on the mat; the
  seven notions (spool, thimble, tape ring, pearl button, gold stud, needle case, cutter) keep their names and are also a
  `<ul>` for keyboard and reader use.
- **Roles** (Cutter, Fitter, Dyer) become three chalk columns; "What the studio refuses to do" is a three-line chalked list.
- **Motion + still path.** Step transitions are 300ms opacity/transform; the tray physics runs only while objects move and
  stops after the settle. Still: the six states are shown as six small worksheets in a column, the tray shows notions at
  rest in a row.
- **Assets.** Caveat (OFL). No pictures; the grid and figure are SVG made for the project.
- **Must keep.** All six steps with text, the notions tray and its names, the three roles, the three refusals, "Enter the
  studio".
- **Param variation.** n/a.

### 4.7 Appointments, `/rmh-fashion/appointments`: "The departures board"

- **Concept.** A fitting is a departure: three salons, three local times, and a board that says which are open and when
  the next fitting leaves.
- **Layout grammar.** Ledger / table-first on a poster ground: a black split-flap board of three rows across the top
  (one row per salon), then a two-column form-and-notes block on yellow. The form is the ticket stub of the selected row.
- **Palette** (scene `board`): poster yellow `#F2C230`, ink `#111111` (11.27:1); board `#0F0F10`, board text `#F4EFE0`
  (16.67:1), amber `#FFB62E` (10.93:1 on the board); form paper `#FFF8E6`, ink `#111111` on paper (17.82:1). Amber on the
  yellow ground is never used for text.
- **Typography.** Inter variable 800 tight (-0.04em), 12vw for the heading "Fittings by appointment." (Swiss timetable
  setting, already vendored); the board in DM Mono 500 capitals 22px in a fixed cell grid; form labels Inter 600 14px.
- **Signature element: the live board.** Each row: `SALON DE LA GALERIE · PARIS · OPEN NOW · CLOSES 19:00` built from
  hours and IANA zones (Paris `Europe/Paris`, Göteborg `Europe/Stockholm`, London `Europe/London`) with
  `Intl.DateTimeFormat`; the open and closed state is text plus a glyph ("● OPEN" / "○ CLOSED, OPENS WED 11:00"), never
  colour alone. On mount and on salon selection the characters flip letter by letter through a short sequence (CSS
  `rotateX` on a 22ms stagger, 16 frames max per cell, ended by `animationend`), which is the page's motion; it re-runs once a
  minute only when the visible state changes, and the minute tick stops with the tab hidden. The date field's
  `min` and `step` and a disabled-day check use the salon's open days (Tue-Sat, Wed-Sun, Mon-Sat). Server HTML renders a
  static row with the hours text, so the page is complete without JS or Intl. The fiction notice stays: "Nothing was sent:
  this booking exists only on this page."
- **Motion + still path.** Flip is one-shot; reduced motion sets final text immediately. No audio.
- **Assets.** Inter (OFL, already in the repo); no pictures; the board is CSS.
- **Must keep.** Three salons with name, city, body and hours; `?salon=` preselects and highlights the row; the form fields
  (name, email, salon, what it is for, preferred date, note), validation, confirmation "Your request is written in the
  book", "Make another request", the fiction disclosure. No data leaves the page.
- **Param variation.** `?salon=` sets the selected row, which sets the stub's salon, the zone and the date constraints.

### 4.8 Studio, `/rmh-fashion/studio`: "The fitting viewport"

- **Concept.** The fitting room as a 3D viewport: the figure on a measured floor with its dimension lines, the wardrobe as
  a docked console.
- **Layout grammar.** Instrument / dashboard: a full-bleed viewport (100svh minus the nav) with the existing
  `FashionStudio` stage, a docked right panel (320px; a bottom sheet at 390px) for wardrobe, dyes, figure, and a bottom
  stats strip. The hero block, arch and gilt frame are removed.
- **Palette** (scene `studio`): `#1B2127` ground, ink `#E6EDF0` (13.71:1), cyan `#7FD6E0` (9.74:1, dimension lines and
  selected state with a glyph and a bold label), muted `#9AA7AE` (6.58:1). The studio's `--site-*` re-point
  (existing mechanism under `.rmhf-studio`) is updated to these values so the shared `Button` and `Slider` keep working.
- **Typography.** DM Mono 12px capitals for the HUD, Italiana (the wordmark face) 28px for the look name, Newsreader for
  help text. No new face.
- **Signature element: dimension lines.** An SVG overlay on the viewport draws a vertical dimension line with arrowheads
  beside the figure labelled with its height in cm, and a horizontal line at the widest layer with its mm offset, positioned
  from the scene's projected figure bounds. The values come from the studio's state (figure height, outermost layer's
  offset). Implementation note: the studio does not currently expose this state. Smallest change: an optional
  `onMeasure?: (m: {heightCm: number; layerMm: number}) => void` prop on `FashionStudio` that does not alter behaviour. If the
  owner declines any change to the studio component, the overlay reads the figure sliders' DOM values instead, or is
  static.
- **Look presets.** "Start from a look" becomes a hanger rail: sixteen small look chips under the viewport (grouped by
  collection), each a link to `?look=<id>`; the page's `key` behaviour (a new look starts a fresh fitting) stays.
- **Motion + still path.** The existing stage loop (starts on demand, stops on settle, off-screen stop) is untouched; the
  overlay only updates on state change. Still: static stage and overlay values.
- **Assets.** None new.
- **Must keep.** Everything the studio does today (turn, undo, rotate buttons, looks, wardrobe, dyes, figure sliders, poke,
  drag-to-turn text), the `?look=` flow, the lazy three.js chunk and its fallback height, the weak-device and no-WebGL
  fallback (`lib/low-end.ts`).
- **Param variation.** `?look=<id>` swaps the look name in the HUD and takes the look's tone as the floor line colour.

### 4.9 Status pages (404, error): "A dropped stitch"

Described in section 1 item 6: stitch line across the screen that stops with a hanging needle (SVG), copy kept. The
not-found state of an unknown collection id uses the same page.

## 5. Implementation order

- **Chunk 1: foundation, index, plan, album, maison.** Scene mechanism in `Layout.tsx` and `rmh-fashion.css`
  (variable groups); new `Nav`, `MenuOverlay`, `Footer`, stitch transition (replace `PageWipe`); fonts script and
  `app/fonts/rmh-fashion.css` changes (drop Great Vibes, per-route links); status pages; `public/rmh-fashion/CREDITS.md`
  and the images; then routes `/rmh-fashion`, `/rmh-fashion/collections`, `/rmh-fashion/collections/$id` (all four
  instances), `/rmh-fashion/maison`. This chunk touches the shared stylesheet, so it lands first and others import its
  scene groups.
- **Chunk 2: lookbook, atelier, appointments, studio.** Each in its own component file and its own lazy chunk; studio
  overlay with the optional `onMeasure` prop; board with `Intl`. Delete the unused ornament, `PageHero`, `GiltFrame`,
  `PinnedScenes`, `Runway` exports at the end of the chunk once nothing imports them.

## 6. Risks

- **Budgets.** Entry bundle must not grow: the scene CSS (a few KB) is the only layout-route addition; fonts and images are
  per-route. Watch `scripts/check-bundle-budget.ts`; GSAP stays in route chunks (as `venture-fx/gsap.ts` does). The
  stylesheet is currently 1,017 lines and one file for every page; the new one is likely larger, so split per page
  (`fashion.<scene>.css` linked from each route) if the shared sheet exceeds its budget.
- **Perf.** Index mask repaint (70vh x 40vw layer) should be profiled on a mid phone; fallback is the still path via
  `lib/low-end.ts`. Lookbook has up to 32 plate SVGs mounted: build plates once and clone, `content-visibility: auto` on
  rows. Plan scroll-scrub is one attribute write per frame.
- **A11y.** Spot beam, loupe and board are decoration over real content: every look is a link or button with a name and
  every board row is text. Contrast is computed above; the muted text on yellow, amber on yellow and safelight on
  colours other than the light-table ground must not be used. Marked frames and open/closed states carry glyph and text.
  The dye fan needs roving tabindex tests; the dimension overlay is `aria-hidden` with the same values in the HUD text.
- **i18n.** About 40 new strings (plan legend, loupe help, board states with plurals for "minutes", ladder captions);
  Arabic mirrors with logical properties; the plan SVG itself does not mirror (a map has a fixed geography) but its
  legend rail does; Caveat, Abril Fatface, Gloock, Instrument Serif and Tenor Sans have Latin coverage only, so each display
  heading falls back to Italiana, then serif, for scripts the face lacks (add `lang`-scoped fallbacks and check Arabic).
  Changed wording is a new key; run `pnpm i18n:extract`.
- **Shared registry files.** Fonts (`scripts/gen-self-hosted-fonts.ts`, `app/fonts/*.css`), `lib/i18n/config.ts` (no new
  namespace is needed), `lib/images/variants.gen.ts` via `pnpm images:variants`, `lib/__tests__/design-sources.test.ts` and
  `asset-provenance-baseline.json` (the new `public/rmh-fashion/` folder needs its `CREDITS.md` in the same commit),
  `lib/verticals.ts` if the nav changes, and the existing `components/rmhfashion/site/__tests__/pages.test.tsx`, which will
  need updating with the markup. The OG cards (`lib/og/static-cards.ts`) are untouched.
- **Studio.** Any change in `FashionStudio.tsx` is a risk to the 3D app; the `onMeasure` prop is optional and additive,
  and the studio's existing tests in `lib/fashion/__tests__` stay green. The studio re-point of `--site-*` tokens must keep
  the contrast of the shared controls (check against the studio palette: 13.71:1 ink, 6.58:1 muted).
- **Licences.** Re-read each Met and ambientCG item at its page when committing (SR5); Met items must come from the Open
  Access set (`isPublicDomain: true`) only. If a page cannot be re-read, the asset waits.
- **Copy.** Copy may be rewritten in the brand's voice but no information is dropped; all existing facts (millimetres,
  hours, salons, stories) are kept.
