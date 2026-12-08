# Rebar & Rutabaga: page identities (design, 2026-12-07)

Status: chunks 1 and 2 built (index, menu, nine course pages, reservations; kitchen, cellar, house, rooms, private
dining). Chunk 3 (visit) follows this document.

> Superseded for all ten pages by the site scheme:
> [2026-12-07-rebar-site-scheme.md](2026-12-07-rebar-site-scheme.md). Display faces and per-page grounds below no
> longer apply (chunk B: house, rooms, private dining, reservations, visit, is on the scheme too).

## Changes from the programme decisions and from the build

These override the design text below where they differ.

- The kitchen is a steel ticket rail with several dockets, not a single docket. No chalk, handwriting or pixel faces
  anywhere on the site.
- Display faces follow the programme's faces registry: Noto Serif Display on the index, Kode Mono on the menu, Anonymous
  Pro on the kitchen, Gilda Display, Gabarito, Baskervville and Bitter on the later pages. Bricolage Grotesque carries
  the course pages. All are self-hosted, Latin-only, from `@fontsource-variable` via `scripts/gen-self-hosted-fonts.ts`.
- The menu title stays "Nine courses. All of them spheres." The calibration plate keeps true size (1 mm = 3.78 px) and
  scrolls horizontally at phone width instead of shrinking.
- The caviar heap on the first course is 300 pearls on a spoon.
- The index uses exposure 0.62 baked into the graded still, so the still and the live WebGL panorama agree. The panorama
  loop runs for 20 s after load or input, pauses off screen or hidden, and falls back to the still for reduced motion,
  low-end devices and context loss.
- Page transitions use the pearl wipe from the shared layout.
- New classes use the `rp-` prefix because the legacy `.rr-root` velvet CSS collides with unprefixed names.

## References (SR1)

- [Casa Momo, Awwwards Site of the Day 2026-12-02](https://www.awwwards.com/sites/casa-momo): warm, quiet minimalism and
  slow type. Took the restraint and the measured spacing. Left its layout, type and imagery.
- LaListe and Blanchette Soho (restaurant sites, seen through Awwwards): looked so as to leave their moves out, namely
  full-bleed food photography and centred serif menus. Nothing taken.
- [Noma, "about our new website"](https://noma.dk/about-our-new-website/): the design stays out of the food's way and
  takes its form from the place.

- [Obys' Design Books, Awwwards Site of the Day](https://library.obys.agency/): a catalogue treated as a shelf of
  objects with an index you scan. Took the idea that the menu page is a scannable register next to one large object (the
  plate), and its row-hover measurements. Left its layout, type and motion.
- [Hotel 6000](https://www.hotel6000.ch/en) (Awwwards nominee, found with the tag search `booking`): looked at how a
  booking flow sits on a plain, ruled page. Took the flat ledger layout of dates; left everything else.
- Scientific specimen plates and a ledger book (non-web): the menu calibration plate is drawn at true size on a scale
  rule, and the reservations page is a ruled ledger with tally marks. Measured, not copied.

Searches were run with the Awwwards MCP (`search_sites` by tag `restaurant` and `booking`, `compare_sites` on Casa Momo,
Hotel 6000 and Obys). The live-page motion tools were not used on other sites. `audit_url` and `analyze_accessibility`
were run on this chunk's own local pages. Nothing was committed from any reference.

### Chunk 2 changes and references (kitchen, cellar, house, rooms, private dining)

- Faces: Anonymous Pro (kitchen dockets), Gilda Display (cellar), Gabarito (house), Josefin Sans (rooms), Baskervville
  (private dining), each Latin-only and self-hosted. The kitchen's DotGothic16 is not used; the LED digits are drawn in
  CSS.
- The kitchen is a steel rail on the pass with one docket clipped per course, printed in steps when scrolled into view.
  The producer map is an offline azimuthal-equidistant Sweden outline with distances to scale.
- The cellar is a descent: a gauge reading depth and temperature from the hall (3.2 m, 19 C) to the store (11 C).
- The house is a horizontal sequence of three years (1963, 1998, today). A plate swings on a damped spring while the
  wheel scrolls it, and stops when it settles.
- Rooms keeps the cyanotype drawing sheet; strokes and type are sized by zoom so line weights stay true at any view.
- Private dining lays the real table plans: 6 to 10 guests along the shop table, 14 to 22 in the hall, a 500 kr deposit
  per guest, with a place and a candle per guest.
- Removed with the old pages: `fx.tsx`, the GSAP wrappers and the venture-fx skins, and 28 unused `.rr-*` classes.

References for chunk 2 (SR1):

- [Never Just a Building, Awwwards nominee](https://neverjustabuilding.org) (tag `data-visualization`): a scroll story
  where a map and a figure carry the argument. Took the idea of a scaled map that is the content (the producers by
  distance). Left its WebGL points, type and layout.
- [Poster Co, Awwwards Honorable Mention](https://posterco.tv/) (tag `poster`): bold, minimal and flat. Took the
  discipline of one idea per screen for the house years. Left its imagery and type.
- [Casa Momo, Awwwards Site of the Day](https://www.awwwards.com/sites/casa-momo): measured spacing in a restaurant
  context, kept from chunk 1 for the private dining page's calm. Nothing copied.
- Non-web: an architect's cyanotype plan sheet (rooms), a kitchen pass with a ticket rail (kitchen) and a cellar
  thermometer log (cellar). Measured, not copied.

The Awwwards MCP was used for `search_sites` by tag (`data-visualization`, `poster`, `editorial`) and `get_site`; one
detail fetch (Incite) returned HTTP 503 and was dropped. Textures are Poly Haven CC0, recorded in
`public/images/rebar-rutabaga/CREDITS.md`.

---

### Chunk 3 changes and references (visit, sweep)

- **House rides the vertical scroll.** A tall block with a sticky stage; the track moves by a CSS scroll-driven
  animation (longhands only, `animation-range` from the view timeline), with holds at each of the fifteen bays, a JS
  fallback that sets `animation-delay` where `animation-timeline` is missing, keyboard buttons and a still list under
  reduced motion, narrow screens and no script. The hall section is a photographic wipe (two treated Poly Haven views,
  then and now), not a drawing.
- **No drawn pictures.** The cellar bottles were deleted rather than redrawn; the old SVG drawings were deleted. What
  stays drawn is information: the room plan, the street diagram, the gauge, pictograms. Every photograph is WebP only,
  with its row in `public/images/rebar-rutabaga/CREDITS.md` and its recipe in `scripts/rebar-images.mjs`.
- **Rooms at 390 px** is a plan 1400 px wide inside a pannable region (keyboard focusable, with a hint), the room list
  scrolls it into view. Kitchen tables become stacked tickets at 760 px and under. The cellar gauge is bounded to its
  content.
- **Visit** is a safety-yellow signage board: the sign at the top is computed in Stockholm time by
  `lib/rebar-rutabaga/hours.ts` (tested), the address is set in Barlow Condensed 700 (Latin, this route only), the
  street diagram has chevrons that march only under no-preference motion and only in view.
- **Sweep.** `ornament.tsx`, `ornament-math.ts`, `useReveals`, the page furniture in `shared.tsx` and the velvet rules
  in `rebar-rutabaga.css` are gone; the stylesheet keeps the tokens, reset and menu overlay the chrome uses.

References for chunk 3 (SR1). The Awwwards index returned no match for the signage and scroll-timeline queries
(recorded), so the references are the galleries and standards named in section 2:

- [Otl Aicher, Munich 1972 pictograms](https://en.wikipedia.org/wiki/Otl_Aicher): the grid and the one-face-in-capitals
  rule. Took the structure of the panel set; drew our own pictograms.
- [Swedish road signage, Transportstyrelsen](https://www.transportstyrelsen.se): the yellow and black pairing and the
  arrow vocabulary. Took the contrast and the chevron rhythm; no sign artwork.
- [Cleveland Museum of Art Open Access](https://www.clevelandart.org/open-access) and
  [Poly Haven](https://polyhaven.com): photographs for the House wipe, treated in the page palette. Took pictures under
  CC0, recorded in CREDITS.

## Rebar & Rutabaga: design document (2026-12-07)

Route `/rebar-rutabaga`. Ten page templates, eleven with the 404/error page. DESIGN ONLY: nothing in the repo was
edited. Contact sheets of the current site: `/tmp/claude-0/s/499345330735/scratchpad/shots/rebar/base/sheet-1280.png`
and `sheet-390.png` (single captures beside them).

## 0. What exists now, and what repeats

Templates (all under `app/routes/rebar-rutabaga/`, one stylesheet `components/rebar-rutabaga/rebar-rutabaga.css`, 2,057
lines, scoped `.rr-root`):

| URL                                | Route file                    | Component                                   | Notes                                                                                                                                                   |
| ---------------------------------- | ----------------------------- | ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/rebar-rutabaga`                  | `index.tsx`                   | `HomePage.tsx`                              | Painted still life, premise + blackletter drop cap, 9-course list, four figures, three doors, closing band                                              |
| `/rebar-rutabaga/menu`             | `menu/index.tsx`              | `MenuPage.tsx`, `MenuGlobe.tsx` (594 lines) | Bill of fare, a globe of pearls, "bath" in 3 steps, price list                                                                                          |
| `/rebar-rutabaga/menu/$course` (9) | `menu/$course.tsx`            | `CoursePage.tsx`                            | `birch-caviar, rye-espuma, oyster-reverse, rutabaga-400, cod-nitro, marrow-pearls, reindeer-smoke, cloudberry-frozen, gravel`; 404 through `isCourseId` |
| `/kitchen`                         | `kitchen.tsx`                 | `KitchenPage.tsx`                           | Pinned service clock, six techniques, brigade table, 11 producers table                                                                                 |
| `/cellar`                          | `cellar.tsx`                  | `CellarPage.tsx`                            | Eight pours, wine/juice card table, facts, "downstairs"                                                                                                 |
| `/house`                           | `house.tsx`                   | `HousePage.tsx`                             | Section A-A engraving, 7-date timeline, four "kept" things                                                                                              |
| `/rooms`                           | `rooms.tsx`                   | `RoomsPage.tsx`                             | Four rooms with small SVGs, materials schedule table                                                                                                    |
| `/private-dining`                  | `private-dining.tsx`          | `PrivateDiningPage.tsx`                     | Two options (pattern shop 6-10, hall 14-22 on Tuesdays), four steps by email                                                                            |
| `/reservations`                    | `reservations.tsx`            | `ReservationsPage.tsx`, `BookingForm.tsx`   | Booking form on `/api/services/rebar-reservations` (GET availability + mine, POST book, DELETE cancel), rules in `lib/rebar-rutabaga/booking.ts`        |
| `/visit`                           | `visit.tsx`                   | `VisitPage.tsx`                             | Plan SVG, address/doors/taxi/parking/phone, access, dress, light, closed                                                                                |
| 404 / error                        | `rebar-rutabaga.tsx`          | `StatusPage.tsx`                            | Inside the restaurant's shell                                                                                                                           |
| `/services/rebar-rutabaga`         | `services.rebar-rutabaga.tsx` | none                                        | 301 redirect to the front door. Stays.                                                                                                                  |

Not in the sitemap but real: the 404 and error pages. Sitemap list is the 13 public URLs plus the nine courses
(`urls.txt`).

**What repeats (read from the sheets).** Every page is black velvet with gilt: the same gold cartouche kicker with
curls, the same Alegreya italic headline top-left, the same three-dot rosette under the head, gilt corner frames around
every figure, the same closing band, the same hairline tables. At thumbnail size the 11 pages are one page. The
"Pronkstilleven" baroque was the brief of 2026-12-06 and is the baseline we leave. Only the candle and the sphere
survive as ideas, and they are now used differently on each page.

## 1. Brand thread (what stays shared, and why)

The thread is chrome only. Everything inside `<main>` is the page's own.

1. **The mark: a pearl on a ribbed bar.** A 1.5 px horizontal line with diagonal rebar ribs every 6 px and one circle
   resting on it, drawn in SVG (about 400 bytes, `currentColor`). It is the favicon-sized emblem in the nav, the divider
   glyph in the footer and the 404's subject. It says both halves of the name in one drawing. It replaces the gilt
   rosette and ornament set (`ornament.tsx`, 365 lines, deleted).
2. **The wordmark.** "Rebar & Rutabaga" in Alegreya 700, 20 px, with the ampersand in UnifrakturMaguntia: the one thing
   kept from the baroque baseline, because it is the name's recognisable joint and costs one 10 KB subset.
   UnifrakturMaguntia is loaded only as an `&` subset (`unicode-range: U+0026`). Nowhere else on the site.
3. **Chrome palette `.rr-chrome` (graphite and candle).** bg `#16191b`, ink `#e6e8ea` (14.38:1), muted `#9aa1a7`
   (6.75:1), accent amber `#ffb45a` (10.03:1 on bg, 11.29:1 on the index black). Nav bar, menu overlay, footer, 404 and
   error use it. Amber is the candle and appears as chrome accent only; the index page owns the amber as a scene colour,
   no other page uses it as its accent.
4. **Nav.** One slim bar: wordmark left, `Reserve` as a solid amber block, `Menu` button right. No seven-item row: the
   overlay is the index of the site.
5. **Menu overlay as the site's contact sheet.** Ten rows (the nine pages and Home). Each row has a 28 px swatch drawn
   from that page's palette (its bg, with its accent as a dot), the page name in Alegreya 28 px, a one-line description
   in muted. A guest sees at once that every page is a different room. Roving focus, `Esc` closes, focus returns to the
   button, 44 px rows. Uses `components/ui` Dialog/Sheet semantics; hand-rolled focus trap removed.
6. **Footer.** A "mill certificate": one 12-column ruled strip in DM Mono 12 px: address (Verkstadsgatan 4, 417 07
   Göteborg), doors (17:15, 20:30, Wed-Sat), seatings, telephone, the booking-opens sentence, email. The mark rests on
   the rule. No gilt, no ornament.
7. **Page transition: the pearl wipe.** On internal navigation a circle in the destination page's bg colour expands from
   the pointer (or the focused link) to cover the viewport in 420 ms (`clip-path: circle()`,
   `cubic-bezier(.65,0,.35,1)`), then the new page is revealed by the same circle shrinking to nothing at 320 ms. The
   destination bg comes from a route-to-bg map (`PAGE_BG` in `lib/rebar-rutabaga/pages.ts`). Replaces the velvet
   curtain. Still path: an immediate cut. It removes itself on `animationend` and on a 900 ms timer so it can never
   stick.
8. **404 and error.** In chrome palette: "This course has left the pass." with the pearl rolling off the end of the bar
   (one 600 ms roll on enter, then still), links to the menu and home, the error page keeps its `reset()` button.
9. **Scoped palette mechanism.** Each page root is `<div class="rr-page rr-p-<name>">` and the stylesheet defines the
   whole group once per page:

   ```css
   .rr-p-menu {
     --p-bg: #f3f3ef;
     --p-ink: #12100f;
     --p-muted: #5b5a55;
     --p-rule: #12100f;
     --p-accent: #b52f15;
     --p-fill: #cf3a1d;
     --p-display: 'Martian Mono Variable', ui-monospace, monospace;
     --p-body: var(--rr-serif);
   }
   ```

   Components read `--p-*`, never hex. The course template sets the same variables from `COURSE_THEME[id]` (a typed
   record in `lib/rebar-rutabaga/theme.ts`, nine entries), so `no-raw-palette-color` is satisfied (colours live in CSS
   groups and one data file that the lint baseline lists). `.rr-root` keeps `html:has(.rr-root)` painting the document
   background, now set from the page's `--p-bg` via a tiny layout effect on route change, so overscroll shows the page
   colour, not velvet.

10. **Per-page assets in per-page route chunks.** `rebar-rutabaga.tsx` loads only the chrome stylesheet and Alegreya
    (preloaded Latin). Each page route's `head()` adds its own CSS file and its own font CSS and preloads its display
    face's Latin file. Heavy bodies (`panorama`, `ledger`, `plan`) are `React.lazy`. The entry cost of the site shell
    falls (the 2,057-line stylesheet, the ornament module and MenuGlobe leave it).

## 2. References (SR1)

Site as a whole:

- [elBulli General Catalogue and its classification pictograms, elBulli Foundation](https://elbullifoundation.com/audioguia/eng/instalacions/53.html):
  took the idea that a kitchen's work is a catalogue classified by technique, one plate per dish with the facts beside
  it; this is the logic of the menu plate and the course datasheet. Left the pictogram drawings and all photography.
- [Noma, "about our new website"](https://noma.dk/about-our-new-website/): took the stance that the design stays out of
  the food's way and takes its form from the place (here the foundry's materials: steel, concrete, one light). Left its
  layout, type and imagery.
- [Bruno Munari, Libri illeggibili and Design as Art](https://en.wikipedia.org/wiki/Bruno_Munari): took the idea that
  each book of a series is built from a different material and structure while staying one author's work; this is the
  rule "ten pages, ten constructions, one wordmark". Left his forms.
- [Awwwards, Food and Drink inspiration](https://www.awwwards.com/inspiration_search/food-drink/): looked at what
  restaurant sites of the day do (full-bleed photo, centred hero, booking widget) so as to leave those moves out.
  Nothing taken; nothing committed (shelf: look).

Per template:

- Index.
  [Bernd and Hilla Becher, typologies of industrial buildings](https://en.wikipedia.org/wiki/Bernd_and_Hilla_Becher):
  took the discipline of one dim, even, frontal light on industrial structure and the long deadpan caption. Left the
  photographs. Also the equirectangular-panorama-as-viewer technique that every 360 viewer uses; our own 3 KB shader.
- Menu. [Charles and Ray Eames, Powers of Ten](https://www.eamesoffice.com/the-work/powers-of-ten/): took the idea of a
  scale you read along one axis, labelled in units, with the object changing size in front of you. Left the film. Also
  vernier-caliper plates as drawn in engineering catalogues: took the baseline-and-ticks drawing of a measuring
  instrument.
- Course. [Ernst Haeckel plates, Biodiversity Heritage Library](https://www.biodiversitylibrary.org/): took the
  specimen-sheet layout, one subject large and still, numbered, with a scale bar and a caption block. Left the drawings.
  The museum object page ([The Met collection](https://www.metmuseum.org/art/collection)) for the datasheet order:
  title, medium, dimensions, provenance, credit line.
- Kitchen. [Hoverstat.es](https://www.hoverstat.es): looked for sites where the page is the physical object; took the
  thermal-docket-as-page idea (a receipt-width column printed line by line) after seeing how few do it with real
  structure. Plus [The Pudding](https://pudding.cool): took the habit of making the chart the story, and an honest axis
  statement under it (our radial map states its scale in words). Left both sites' code and designs.
- Cellar. [Neal Agarwal, Deep Sea](https://neal.fun/deep-sea/): took the scroll-as-descent with a depth meter and the
  darkening with depth. Left everything visual: ours is a stone vault with a gauge in metres and a temperature falling
  from 19 to 11 degrees. Look only.
- House. [Alvar Aalto's section drawings, Alvar Aalto Foundation](https://www.alvaraalto.fi/en/): took the idea that a
  section drawing is the page, read left to right, with events as annotations on one structure. Left the drawings. And
  the overhead crane itself: an actual crane's pendulum physics.
- Rooms. [Anna Atkins, Cyanotype Impressions, NYPL Digital Collections](https://digitalcollections.nypl.org/): took the
  white-on-Prussian-blue monochrome of the cyanotype and, from architects' blueprints, the sheet with grid references
  and a title block. Left the plates. Look only; the drawing is ours.
- Private dining. [Judy Chicago, The Dinner Party, Brooklyn Museum](https://www.brooklynmuseum.org/eascfa/dinner_party):
  took the top-down, place-by-place view of a long table as the way to show who sits where. Left the work. Also airline
  seat-selection maps: took the idea of a plan you change by choosing a number.
- Reservations. [Split-flap displays (Solari)](https://en.wikipedia.org/wiki/Split-flap_display) and the paper
  restaurant reservation book: took the table-first reading of availability (nights down, seatings across) and tally
  marks for taken seats. Left the flap mechanics: ours is the ledger, ruled in navy and red on green paper.
- Visit. [Otl Aicher, Munich 1972 pictograms](https://en.wikipedia.org/wiki/Otl_Aicher) and Swedish road signage
  ([Transportstyrelsen](https://www.transportstyrelsen.se)): took the grid of pictograms, the single typeface in
  capitals and the arrow vocabulary; the safety-yellow weighbridge sign colour. Left their pictograms and the Tratex
  face; ours are drawn from scratch and set in Barlow Condensed.

The self-check: each page was set in mind beside two of these (Visit beside a Trafikverket sign; Rooms beside an Atkins
plate) and no two of our pages share a ground, a face or a skeleton. The test for any chunk is the contact-sheet test in
section 6.

## 3. Templates

Shared rules for every template below (not repeated in each section): text 4.5:1 and non-text 3:1 at the worst point
(text over the photographs sits on a flat scrim measured at its worst pixel); state by glyph or label as well as colour;
44 px targets; focus ring `outline: 2px solid var(--p-ink)` (on yellow and white pages) or `var(--p-accent)` where that
holds 3:1 against the bg; logical CSS; every string `t('key', {defaultValue})` with new keys for changed wording;
`text-wrap: balance` on display, `pretty` on paragraphs; `hanging-punctuation: first`;
`font-variant-numeric: tabular-nums` in data; measure 55-72ch. Body face stays Alegreya (continuity) unless stated. Data
face DM Mono (site face) unless stated. Palettes are `.rr-p-*` groups.

### 3.1 Index `/rebar-rutabaga`

- **Concept.** You stand in the hall at nine per cent light and the only light is a candle you carry.
- **Layout grammar.** Full-bleed scene poster (one viewport), then a typeset poster page, a hanging rail, running type,
  three ruled rows. Not hero + cards.
- **Palette `.rr-p-index`.** bg `#0b0907`; ink `#ece4d4` (15.73:1); muted `#a79d8a` (7.41:1); accent amber `#ffb45a`
  (11.29:1); rule `#3a322a` (non-text, decorative only); button text `#0b0907` on amber 11.29:1.
- **Typography.** Instrument Serif (Latin, 400 and 400 italic): h1 `clamp(64px, 13.5vw, 208px)` / 0.86, tracking
  -0.03em, three lines "Rebar / & / Rutabaga" stacked, the `&` in italic amber; the premise line 96 px/0.95; ledger
  sentence 56 px/1.1; row names 72 px. Body Alegreya 19/1.6 at 62ch. Readouts DM Mono 12 px uppercase, tracking 0.08em.
- **Signature: the lit hall.** A live panorama of an industrial hall under crane rails, rendered by a raw WebGL2
  fragment shader (no three.js, no library): a full-screen triangle; the shader turns pixel coordinates into a ray from
  `uYaw, uPitch, uFov`, converts to equirectangular UV and samples one texture. Light model in the same shader: base
  exposure `0.09` (the 9 % of the copy is literally the number), plus a candle term
  `pow(max(dot(ray, uCandleDir), 0.), 18.)` times `0.9`, amber tint `vec3(1., .66, .35)`, flicker `1 + 0.04*noise(t*8)`,
  film grain `hash(uv + t)*0.03`. The candle direction follows the pointer; with keyboard it sits at view centre. Drag,
  touch-drag, arrow keys and `Home` look around (yaw free, pitch ±35°). Idle drift 0.6°/s until first input. Data
  driving it: exposure 0.09 and the 24 bulbs (24 tiny fixed bright points are not drawn: the sky is simply dark). A
  `<button>` "Look around" is not needed: the canvas is focusable (`role="application"` is avoided: it is `role="img"`
  with `aria-label="The hall, lit by one candle. Arrow keys turn the view."` plus `tabindex=0`). Built in
  `components/rebar-rutabaga/Panorama.tsx` (lazy, ~3 KB min). Frame loop renders only while pointer/drag/drift/flicker
  is active, pauses when hidden or off screen (IntersectionObserver), stops after 20 s of idle by freezing flicker.
  Clamped `devicePixelRatio ≤ 1.5`.
- **Motion character.** Slow, dark, breathing: a drifting view, a flicker at 8 Hz bandwidth under ±4 %. Page body: rows
  rise 12 px and fade over 500 ms on enter (`Arrive`). Hanging rail: the trolley travels on hover/focus with 350 ms
  ease-out.
- **Still path.** Under reduced motion, `motionStill()`, no WebGL, weak device (`lib/low-end.ts`) or context loss: a
  static 1600 px graded crop (`hall-1600.webp`) with a CSS `radial-gradient` candle pool fixed at 58 % / 62 %, no drift,
  no flicker, no drag. The static image is also the LCP image and is shown at first paint, the canvas cross-fades over
  it after texture upload.
- **Assets.**
  - [Poly Haven, Industrial Workshop Foundry](https://polyhaven.com/a/industrial_workshop_foundry): HDRI, photography
    Dimitrios Savva, processing Jarod Guest, CC0. Take the tone-mapped JPG, desaturate 60 %, lower, grade warm, resize
    to 4096 x 2048 AVIF (q 55, about 260 KB) and a 1600 x 900 crop WebP (about 70 KB). Why: it is a steel-fabrication
    hall with overhead cranes and rails, the same room type as the foundry; heavily graded it is atmosphere, and the
    caption says plainly what it is ("A fabrication hall with an overhead crane, standing in for ours. Ours has the same
    rail and fewer bulbs.").
  - Instrument Serif (Fontsource, OFL-1.1, with licence text beside the files).
  - Record rows: `public/images/rebar-rutabaga/CREDITS.md` (the folder already holds 5 unrecorded files, in
    `asset-provenance-baseline.json`: the new record lists the new files and says "the five older files are unchecked").
- **Must keep.** Kicker "Göteborg · since 2021", the hero sentence about nine spheres on blackened steel, "Two stars",
  "Wed – Sat", "SEK 1,450", CTAs "Read the menu" and "Reserve a table", the premise title and story paragraphs and "The
  story of the house" link, the nine-course list with diameters and temperatures (now the rail), the four figures (1963,
  9 %, 22, 400 with their sentences), three doors (rooms, kitchen, cellar with their copy), the closing line and
  "Bookings open on the first of each month at 09:00 CET".
- **Sections.**
  1. Scene 100svh: canvas, h1 bottom-left over a flat `rgba(11,9,7,.72)` scrim strip at its worst point 15.7:1
     effective, three DM Mono readouts along the bottom edge (stars / nights / price), CTAs bottom-right: "Reserve a
     table" solid amber, "Read the menu" underlined text link.
  2. Premise: the title in 96 px spanning 10 of 12 columns, the story in two Alegreya columns below, first line with a
     hanging opening quote. No drop cap.
  3. The rail: an SVG crane rail across the full width with a trolley; nine spheres hang from it on cables whose length
     is the diameter drawn at 1 mm = 1 CSS mm (2 mm to 38 mm, true to the menu plate), each a link with its name and "26
     mm · 52 °C" beneath. Hover or focus moves the trolley above that sphere. At 390 px it is a horizontal scroll-snap
     strip.
  4. Figures as one running sentence in 56 px Instrument Serif: "Poured in **1963**. Lit at **9 %**. **22** covers,
     never one more. **400** days in salt." Each numeral in amber italic; each carries its original sentence as a
     footnote line in muted 15 px below. No stat boxes.
  5. Three doors as full-width ruled rows (name 72 px, description, "Go in →"); the hover shifts the row 12 px
     inline-start and brightens the rule.
  6. Close: the line in 56 px and the booking sentence.
- **Param variation.** n/a.
- **Cost.** About +330 KB images on this page only (AVIF + WebP), +3 KB JS, Instrument Serif about 50 KB for two Latin
  files, preloaded. WebGL: one context, one draw call per frame, fragment cost low at DPR 1.5 (a texture fetch and a few
  `pow`). Verify on a phone with `audit_url` on the built page; stated in the PR.

### 3.2 Menu `/rebar-rutabaga/menu`

- **Concept.** A calibration plate: nine spheres laid on a millimetre scale at true size, which you can re-sort by
  order, diameter or temperature.
- **Layout grammar.** Instrument plate, then ledger. A horizontal measuring plate (full bleed, ruled), a nine-row ruled
  table, a three-step process strip, a leader-dot price list. Light ground.
- **Palette `.rr-p-menu`.** bg `#f3f3ef`; ink `#12100f` (17.06:1); muted `#5b5a55` (6.21:1); accent text `#b52f15`
  (5.58:1); accent fill `#cf3a1d` for shapes only (non-text 3:1 against bg holds: 4.41:1); white on `#b52f15` buttons
  6.21:1.
- **Typography.** Martian Mono variable (width axis 75-112): "01" to "09" numerals at 140 px width 112, weight 300; page
  title "Nine courses. All spheres." in Martian Mono 600, 56 px, uppercase, width 90, tracking -0.02em; table text
  Martian Mono 13 px. Body Alegreya 17.
- **Signature: the plate.** An SVG 1:1 plate: 1 mm = 3.78 CSS px (96 dpi reference pixel), so 2 mm is 7.6 px and 38 mm
  is 144 px, the nine discs total about 620 px and fit at 1280 in one row. Axis ticks every millimetre, labelled
  every 5. A segmented control sorts the discs along three axes: "Running order" (x by course number), "Diameter" (x =
  mm on the ruler) and "Temperature" (y = °C on a vertical scale 0-70). Switching FLIPs the discs 500 ms with 30 ms
  stagger. A `range` input is the vernier: drag (or arrows, 1 mm steps) and a cursor line reads out the diameter and
  names the courses within ±1 mm in an `aria-live="polite"` line. Technique is encoded as fill pattern, not colour:
  direct = solid, reverse = ring, frozen-reverse = hatch, fluid-gel = dots, espuma = bubbles, aerogel = stipple; the
  signature course (rutabaga) carries the vermilion fill and the label "The one on the sign". Hover a table row and its
  disc rings; focus works the same. All discs are links to their course. Data: `COURSES` (`diameterMm`, `tempC`,
  `technique`, `signature`). Built in SVG with `framer-motion` layout (installed). About 7 KB of component code.
- **Motion character.** Mechanical and exact: 500 ms `cubic-bezier(.65,0,.35,1)` slides, discs settle with a 120 ms
  ease-out nudge. Nothing floats.
- **Still path.** Sort changes jump with no FLIP; the vernier updates text only; plate is complete as drawn.
- **Assets.** Martian Mono (Fontsource, OFL-1.1). The six fill patterns and ruler are original SVG, rows in
  `components/rebar-rutabaga/CREDITS.md` ("original, drawn for the project"). No photographs.
- **Must keep.** Kicker "The tasting menu", "Nine courses. All of them spheres." and its lede, per-course
  name/technique/mm/°C/pairing note, the signature flag, the "bath" three steps (Bind, Drop, Hold with copy), the price
  block (`MENU_PRICE_SEK`, wine, juice, at table 2 h 50 min, service included, menu changes four times a year), CTAs to
  reserve and to the cellar, the closing line. The globe becomes this plate: nothing in its copy is lost (its list was
  the nine courses).
- **Sections.** (1) Title block with a 140 px "9" in Martian Mono and the lede, and the plate directly below the fold
  line at 1280. (2) The ledger: nine ruled rows (no, name, technique, mm, °C, pairing). (3) The bath as a three-column
  strip of technical drawings (beaker with alginate, drop into calcium bath, rinse), 1 px line. (4) "What it costs":
  leader dots between label and value. (5) Close.
- **Param variation.** n/a (it links to the nine).
- **Cost.** No images. Martian Mono variable Latin about 45 KB, preloaded. Drops MenuGlobe (594 lines) and the globe
  dependency from this route.

### 3.3 Course `/rebar-rutabaga/menu/$course` (nine instances)

- **Concept.** One sphere at its own scale, in its own colour, pinned in place while its datasheet scrolls past, and you
  can bite it.
- **Layout grammar.** Split-screen: a sticky specimen stage (left 46 %, 100svh) and a scrolling datasheet (right). On
  390 px the stage is sticky at the top, 42svh, with the sheet scrolling under it. The sheet is an object label, not
  cards: ruled `dl`, one equation line, two prose blocks, neighbour navigation.
- **Palette: nine scoped sets** (`COURSE_THEME`), each bg / ink / accent / muted, contrast on bg:

  | Course            | bg        | ink       | accent    | muted     | ink / accent / muted |
  | ----------------- | --------- | --------- | --------- | --------- | -------------------- |
  | birch-caviar      | `#17211a` | `#eef3e4` | `#d6f08a` | `#a9b8a0` | 14.64 / 13.15 / 7.92 |
  | rye-espuma        | `#241d12` | `#f3ead2` | `#e0b44a` | `#b3a888` | 13.90 / 8.57 / 7.05  |
  | oyster-reverse    | `#1a2327` | `#e6eeef` | `#9fd0d6` | `#9db0b4` | 13.58 / 9.49 / 7.08  |
  | rutabaga-400      | `#22132a` | `#f4eaf6` | `#e8c27a` | `#b9a3c0` | 15.02 / 10.40 / 7.59 |
  | cod-nitro         | `#101b2b` | `#e8f0fa` | `#8fc4ff` | `#97a9bf` | 15.06 / 9.48 / 7.20  |
  | marrow-pearls     | `#2b1013` | `#f6e4e2` | `#ff9a8c` | `#c4a09c` | 14.43 / 8.64 / 7.47  |
  | reindeer-smoke    | `#1d1b20` | `#ebe8ee` | `#b9a7d9` | `#a9a4b0` | 14.07 / 7.80 / 7.01  |
  | cloudberry-frozen | `#2c1a05` | `#fbe9c9` | `#ffc24d` | `#c2a982` | 14.00 / 10.40 / 7.39 |
  | gravel            | `#1c1c1e` | `#e9e6e1` | `#cfcac2` | `#a3a09b` | 13.67 / 10.44 / 6.53 |

  The chosen colour is the food: sap green, rye gold, sea grey, swede plum with cream flesh, frost blue, lingonberry,
  juniper smoke, cloudberry amber, graphite.

- **Typography.** Bricolage Grotesque variable (opsz, wdth 75-100, wght 200-800): the course name at
  `clamp(48px, 7vw, 112px)`, and the axes carry data: `wdth = 75 + 25*(diameterMm-2)/36` (the big sphere has wide
  letters), `wght = 300 + 4*tempC` capped at 700 (cold courses thin, hot heavy; 2 °C gives 308 and 66 °C gives 564). The
  running number ("04") sits behind in Bricolage 200 at 220 px, filled in the accent at 18 % opacity (decorative,
  non-text). Datasheet labels DM Mono 12 uppercase; values Alegreya 19. Body Alegreya.
- **Signature: the specimen and the bite.** An SVG sphere drawn per technique from a seeded PRNG
  (`mulberry32(hash(id))`, so a course is the same on every visit): direct = solid pearl, thick skin ring, soft inner
  highlight; reverse = thin skin, bright liquid core; frozen-reverse = frost needles (28 radiating polylines, lengths
  from the seed) on a cold rim; fluid-gel = a tight pack of 18 small pearls; espuma = foam, about 220 non-overlapping
  circles with a log-normal size distribution; aerogel = stipple of about 900 dots with a dense edge. The caviar
  instance is 300 two-millimetre pearls (the copy says three hundred) heaped on a spoon silhouette. Scale bar: the stage
  scales so the sphere fills 62 % of the stage; the bar is drawn 10 mm times that zoom with its label. A mercury
  thermometer left of the sphere fills to `tempC` on a −20 to 70 °C axis. A "Bite" button (press and hold, or `Space`;
  `aria-pressed`) ruptures the skin: the skin path breaks at a point, a liquid path spreads as a puddle over 600 ms and
  the thermometer value is shown in the caption; release resets. In the bath section of the sheet, a ring timer scrubs
  with scroll through the course's set time (`bathSec`, a new numeric field added to `menu.ts`: 45 s caviar, 180 s
  rutabaga, 90 s oyster and so on from the existing bath strings). Built as `components/rebar-rutabaga/Specimen.tsx`
  (SVG, no canvas), at most 900 elements, `will-change` none. About 6 KB.
- **Motion character.** Slow, glassy, one gesture. The rupture is the only fast moment (240 ms), the rest eases at
  500-700 ms.
- **Still path.** Static sphere; "Bite" toggles between intact and ruptured frames (no animation); ring timer shows its
  number only.
- **Assets.** Bricolage Grotesque (Fontsource, OFL-1.1); every sphere is generated vector (record: "original, generated
  by `Specimen.tsx` from a seeded PRNG"). No raster.
- **Must keep.** `isCourseId` 404, per-course head (name, description, OG card), "Course {{no}} of nine", the signature
  flag, the facts list (Technique, Diameter, Served at, The bath, In the glass, Juice pairing, Allergens), the "how it
  is set" technique text and kitchen link, the producer text, previous/next navigation with its first/last cases ("Back
  to the bill of fare", "Then coffee, or the cellar"), the closing line, the "10 mm at the scale of the sphere" note
  (now the scale bar).
- **How an instance varies.** Palette (table), width and weight axes (data), sphere construction, size and thermometer
  level (data), the stage's background motif: frost-crystal grid for the two frozen courses, no motif for others. The
  signature course adds a 400-tick strip across the sheet's head (one tick a day in salt, the last 14 in accent) and the
  label "The one on the sign". Gravel's page has no thermometer rise to speak of (18 °C, room) and shows its stipple on
  a flat graphite stage.
- **Cost.** About 6 KB code, Bricolage variable Latin about 60 KB. No images.

### 3.4 Kitchen `/rebar-rutabaga/kitchen`

- **Concept.** The pass ticket: one seating printed as a kitchen docket, line by line, from the moment you sit down to
  the last plate.
- **Layout grammar.** Long narrow ticket column (about 560 px) of four dockets stacked on a stainless ground, a clock
  gutter on the left and a course indicator on the right. Dockets: SERVICE, PREP SHEET, STATIONS, SUPPLIERS. One
  continuous printing scroll, not sections of cards.
- **Palette `.rr-p-kitchen`.** stainless bg `#262b30`; paper `#efece2`; ink on paper `#1b1a17` (14.72:1); muted on paper
  `#5d5a50` (5.84:1); stamp red on paper `#9c2a10` (6.46:1); on stainless: text `#ece8dc` (11.66:1), muted `#9aa3ab`
  (5.58:1), LED cyan `#4fd1e8` (7.90:1).
- **Typography.** DotGothic16 (dot-matrix) for docket heads, numerals and the LED clock, 22-28 px uppercase; DM Mono
  14/1.55 for all ticket text at 44ch; paper text everywhere except gutters.
- **Signature: the printing docket and the clock.** A fixed printer slot (a 14 px stainless bar with an inner shadow)
  sits at the top of the viewport; each docket "prints" out of it: lines reveal in steps (`clip-path: inset(0 0 100% 0)`
  to `inset(0)` with `steps(6)`, 40 ms per line, capped at 1.2 s a docket) as the docket enters the viewport. The gutter
  clock is a sticky LED readout in cyan DotGothic: scroll progress through the SERVICE docket maps to 0:00-2:50; each
  course line is stamped "LEAVES PASS 0:41" in `LEAVES_PASS_MIN`; the right-hand column of nine small circles fills as
  the clock passes each (filled circle plus the number: not colour alone). The SUPPLIERS docket carries a printed map
  slip: an azimuthal-equidistant projection centred on Göteborg, rings at 100, 500 and 1,000 km labelled in the legend
  ("radius is true distance, linear"), Sweden's outline in 1 px line and the eleven producers as numbered dots at their
  true bearing and the `km` of the data table (cod 2 km and coffee 4 km sit in the centre cluster and are listed in the
  legend). Data: `LEAVES_PASS_MIN`, `COURSES`, the producers table (name, from, km, since) extended with `lat/lon`.
  Built with plain DOM and CSS for the print effect; the map is an inline SVG whose outline path is generated once
  offline (below). About 5 KB code plus a 4 KB path.
- **Motion character.** Mechanical and discrete: steps, never tweens. A 6-step print per line; the LED digits flip with
  no ease.
- **Still path.** Everything printed at once; no clock animation; the SERVICE docket shows the nine "leaves the pass at"
  lines as a visible list (the screen-reader-only list becomes the visible one), the clock gutter is hidden.
- **Assets.** DotGothic16 (Fontsource, OFL-1.1). Sweden outline: [Natural Earth](https://www.naturalearthdata.com)
  admin-0 countries 50 m via `world-atlas` (ISC), public domain, projected and simplified offline with d3-geo (dev tool,
  run once, not a runtime dependency) into `lib/rebar-rutabaga/sweden-outline.ts`; record row in
  `lib/rebar-rutabaga/CREDITS.md`. Brushed stainless is CSS only (`repeating-linear-gradient` plus a 2 KB inline SVG
  noise).
- **Must keep.** "Nine courses in two hours and fifty minutes" with its lede and the nine leave times, the six
  techniques with their descriptions and the courses that use them ("On tonight's menu:"), the brigade table (six
  stations, counts, duties), the producers table (eleven rows with km and since, the caption), the closing line. Tables
  stay real `<table>`s printed as docket lines: the map is the added drawing.
- **Param variation.** n/a.
- **Cost.** DotGothic16 Latin about 30 KB; no images; no GSAP (`usePinnedScene` no longer needed here).

### 3.5 Cellar `/rebar-rutabaga/cellar`

- **Concept.** A descent: from the hall's slab down 3.2 metres to the old oil store, where the pairings are the bottles
  you pass.
- **Layout grammar.** Vertical section drawing read downwards (depth axis), with a fixed gauge. Not a table-led page:
  the card is racks.
- **Palette `.rr-p-cellar`.** bottle green bg `#0d2a22` darkening to `#051a14` at depth; ink `#e8efe9` (13.09:1); muted
  `#9fb5aa` (7.05:1); foil copper `#e9c0a0` (9.12:1 on bg).
- **Typography.** Gloock (high-contrast display serif): wine names 44-56 px, section heads 64 px, tracking -0.01em;
  depth gauge numerals DM Mono 13 px tabular; body Alegreya 18. Small caps via `font-variant-caps: all-small-caps` for
  producers.
- **Signature: the depth gauge.** A fixed left rail (a vertical ruler, ticks every 10 cm, labelled every 50 cm, 0.0 m at
  the slab to 3.2 m) with a marker following scroll and two live readouts: depth in metres and temperature falling from
  19 °C (the hall) to 11 °C (the store), both from the copy. Behind the page the vault photograph is fixed and darkens
  and cools with depth; the concrete slab band at the top is a tiled concrete texture. At 3.2 m the final field is 1,400
  dots (35 x 40) in a quiet grid, one for each bottle, and a sweep lights them as the gauge arrives. The pairing card is
  nine racks: each course a horizontal row with the number, a wine bottle outline, a juice bottle outline (different
  silhouette), the wine name in Gloock, the juice name beneath, and the producer; the birch caviar row has no wine
  ("None. It would be in the way.") and says so. Scroll-linked with CSS `animation-timeline: scroll()` where supported,
  GSAP ScrollTrigger scrub otherwise. About 70 lines of JS.
- **Motion character.** Continuous, heavy, scroll-owned: nothing moves unless you scroll; the dark deepens linearly.
- **Still path.** No scrub: gauge is static and printed with the depth next to each section ("0.4 m", "0.8-2.6 m", "3.2
  m"), photograph at one fixed grade.
- **Assets.**
  - [Poly Haven, Castle Zavelstein Cellar](https://polyhaven.com/a/castle_zavelstein_cellar): HDRI, Andreas Mischok,
    CC0; take the vault with the window from the tone-mapped JPG, crop 2400 x 1400, grade to green-black (duotone,
    pre-baked), AVIF about 120 KB. Caption in the page says what it is ("A stone vault, not ours.").
  - [Poly Haven, Hangar Concrete Floor](https://polyhaven.com/a/hangar_concrete_floor): texture, Dimitrios Savva, CC0,
    1k greyscale tile, about 60 KB, for the slab band.
  - Gloock (Fontsource, OFL-1.1). Bottle outlines original SVG.
  - Record: `public/images/rebar-rutabaga/CREDITS.md`.
- **Must keep.** "Eight pours for nine courses" and its lede, the course-by-course card (wine and juice per course,
  prices `WINE_PAIRING_SEK`, `JUICE_PAIRING_SEK`), facts (1,400 bottles, 11 °C, 3.2 m, twelve by the glass changed
  weekly, corkage 450 kr one bottle per table), "The foundry's oil store" and the non-drinkers paragraph, the closing
  line "The first glass is birch sap, and it is on the house."
- **Param variation.** n/a.
- **Cost.** About +180 KB images on this page, +2 KB JS, Gloock about 25 KB.

### 3.6 House `/rebar-rutabaga/house`

- **Concept.** A crane rail you ride sideways: sixty-three years on one slab, each date a load hung from the hook.
- **Layout grammar.** Horizontal scroller. Desktop: a pinned 100svh stage whose track translates in x with vertical
  scroll (about 700vw of track); a drawn rail and trolley fixed in the upper third. Mobile and no-script: native
  horizontal swipe with scroll-snap (no scroll-jacking) or, in the still path, a plain vertical list.
- **Palette `.rr-p-house`.** concrete bg `#b9b5ab`; ink `#17140f` (8.97:1); muted `#3b362d` (5.86:1); oxide text
  `#6f270b` (5.21:1); oxide fill `#a63f17` for drawn shapes only; plates `#e9e5da`.
- **Typography.** Familjen Grotesk variable (Swedish-drawn; weight 700): the years at `clamp(120px, 24vw, 340px)`,
  tracking -0.05em, line-height 0.8; plate titles 32 px uppercase tracking 0.02em; body Alegreya 18/1.6, 55ch. Labels DM
  Mono 12.
- **Signature: the crane ride and its pendulum.** A fixed SVG rail with a trolley and a hook; each date's plate hangs
  from the hook on a cable; as the track moves, the plate swings: a damped spring (`k = 38, c = 5.5`) driven by scroll
  velocity, applied as `rotate()` on the plate (max ±7°). The loop runs only while `|angle| > 0.02` or the velocity is
  non-zero and stops otherwise. The first bay is the section A-A engraving as an SVG of the hall truss in two states
  split by a vertical wipe line you drag (1963-98 half: crane and rebar cages; 2021 half: six tables, 22 chairs, 24
  bulbs). Bays in order: Section A-A, 1963, 1971, 1998, 2019, 2021, 2023, 2025, then four "kept" things (the slab, the
  crane rail, the weighbridge, the 212 templates). Data: the seven dates, the figures (forty tonnes a day, ten-tonne
  crane, 6.2 m rail height, 212 templates). Built with GSAP ScrollTrigger (installed) and about 40 lines of spring; the
  wipe uses pointer events plus keyboard arrows.
- **Motion character.** Heavy and weighted: nothing starts or stops quickly; the swing damps over about 1.2 s.
- **Still path.** No pin, no swing: a vertical list with each year as a heading, the engraving as two static halves side
  by side, the kept items as a list. Complete.
- **Assets.** Poly Haven (CC0): [Rebar Reinforced Concrete](https://polyhaven.com/a/rebar_reinforced_concrete) (Amal
  Kumar) for the 1963 bay and the cover; [Hangar Concrete Floor](https://polyhaven.com/a/hangar_concrete_floor)
  (Dimitrios Savva) for the slab; [Corrugated Iron](https://polyhaven.com/a/corrugated_iron) (Jenelle van Heerden,
  Dimitrios Savva) for the 1998 bay. All desaturated to greyscale, 800 px AVIF, about 40 KB each, used as plate
  backgrounds under a flat scrim and with multiply on the bay. Familjen Grotesk (Fontsource, OFL-1.1). Record:
  `public/images/rebar-rutabaga/CREDITS.md`. Read each item's licence on its page on the day.
- **Must keep.** "A foundry that kept its floor" lede, the A-A engraving and its two paragraphs, the seven timeline
  entries with copy, the four "kept, not restored" items with copy, "Cross the weighbridge. Nobody will read the
  number."
- **Param variation.** n/a.
- **Cost.** About +120 KB images, GSAP lazy chunk shared with the site (already installed), Familjen Grotesk about 35
  KB.

### 3.7 Rooms `/rebar-rutabaga/rooms`

- **Concept.** The building as a drawing sheet: four rooms, one plan, and you zoom into each.
- **Layout grammar.** Plan-first: one large SVG drawing sheet (title block, grid references A-D by 1-6, scale bar), a
  right-hand schedule, a room selector. Mobile: sheet on top, `Tabs` below, schedule beneath.
- **Palette `.rr-p-rooms`.** cyanotype bg `#0c3558`; line and text `#eaf2f7` (11.13:1); secondary lines `#a9c4d8`
  (6.95:1); annotation yellow `#f5e27a` (9.63:1).
- **Typography.** Josefin Sans variable (geometric, drafting lettering), weights 400-600, uppercase, tracking 0.12em:
  room titles 40 px/1.05, grid labels and title block 12 px; no hairline weights (min 400 for legibility on blue). Body
  Alegreya 17. Dimension numerals DM Mono 12.
- **Signature: the measured plan.** A scale-true plan at 1:100 (the hall is 31 x 14 m from the copy): walls, the six
  steel tables, 22 chairs, the bath along the wall in view of every chair, the pattern shop off the hall (ten seats, the
  room of 212 templates), the weighbridge at the entrance. Dimension lines with arrowheads and values recompute for the
  selected room. On load the sheet draws itself in layers (walls 500 ms, furniture 400 ms, dimensions 300 ms,
  `stroke-dashoffset`); selecting a room (click, arrow keys, or the tabs) animates the `viewBox` 700 ms to frame it,
  dims the rest to 25 %, and swaps the schedule. A live coordinate readout in the title block follows the pointer in
  metres. Data: a typed geometry file `lib/rebar-rutabaga/plan.ts` (rooms, tables, chairs), the `meta` of each room (15
  minutes; step-free; 22 covers; 31 x 14 m; 4 °C; up to 10 guests; private), and the materials schedule (Ref, Element,
  Specification). Built with SVG and GSAP (or `viewBox` interpolation by hand, 20 lines).
- **Motion character.** Draughtsman: lines are drawn, the camera glides, nothing bounces.
- **Still path.** The sheet is shown fully drawn; selection snaps the viewBox with no glide; no pointer readout motion.
- **Assets.** Josefin Sans (Fontsource, OFL-1.1). The plan is original; record row says so. Reference: Atkins cyanotype
  (look only).
- **Must keep.** Four rooms (weighbridge, foundry hall, the bath, the pattern shop) with their copy and meta, "Room N of
  four", the materials schedule table, the closing "The pattern shop seats ten." with links to private dining and
  reservations.
- **Param variation.** n/a (the four rooms are in-page state).
- **Cost.** About 12 KB JS, plan geometry about 6 KB, Josefin variable about 40 KB, no images.

### 3.8 Private dining `/rebar-rutabaga/private-dining`

- **Concept.** The table from above: tell it how many and it lays itself.
- **Layout grammar.** Split screen: a sticky top-down tablescape on the left, a letter column on the right (options,
  steps, contact). The letter is one narrow column of running prose with ruled facts, not cards.
- **Palette `.rr-p-private`.** linen bg `#f0e8d6`; ink `#241a14` (13.97:1); muted `#5f5446` (6.06:1); oxblood `#7a1f2b`
  (8.37:1); table steel `#2a2a2a` (drawn); candle flame `#d98a1a` (drawn, non-text).
- **Typography.** DM Serif Display for the big total (`SEK 14,500` at 88 px) and section heads (48 px); the letter in
  Alegreya italic 20/1.6; facts DM Mono 13. Numerals lining via `font-variant-numeric: lining-nums`.
- **Signature: the tablescape that lays itself.** The 5.4 m blackened-steel plate drawn at 118 px per metre (640 px)
  with place settings: charger (30 cm disc), plate, glass, knife and fork hairlines, a candle between every two guests
  (`ceil(guests/2)`). A segmented control chooses "The pattern shop" (6 to 10, any service night) or "The whole hall"
  (14 to 22, Tuesdays from 19:00; six tables laid in a plan); a stepper sets the number. Chargers FLIP into new
  positions over 450 ms with 25 ms stagger. Live outputs beside it in `aria-live="polite"`: total
  (`guests x MENU_PRICE_SEK`), deposit (500 kr x guests), the rule that applies ("minimum fourteen"; "no room fee").
  "Write to the house" builds the `mailto:` to `bord@rebarochrutabaga.se` with the number, mode and a date line
  prefilled (the current email flow stays). Data: `MENU_PRICE_SEK`, guest limits, deposit (500 kr), candles.
- **Motion character.** Hospitable and brief: place settings arrive in a ripple from the head of the table.
- **Still path.** Places jump to position; no stagger.
- **Assets.** DM Serif Display (Fontsource, OFL-1.1). A faint linen weave from
  [Poly Haven, Rough Linen](https://polyhaven.com/a/rough_linen) (colormass, Rico Cilliers, CC0): greyscale 512 tile,
  about 30 KB, `mix-blend-mode: multiply` at 6 % over the bg (non-text). The tablescape is original SVG. Record:
  `public/images/rebar-rutabaga/CREDITS.md`.
- **Must keep.** Lede, the two options with guests/price/when and their copy, the four steps by email, the deposit and
  notice rules, the closing "Tell us the date. We will lay the table." and the write-to link.
- **Param variation.** The drawing and numbers are the state: mode and guests.
- **Cost.** About 6 KB JS, DM Serif about 30 KB, one 30 KB texture.

### 3.9 Reservations `/rebar-rutabaga/reservations`

- **Concept.** The reservation book: one open month ruled into nights and seatings, 22 seats each, and you write your
  name on a line.
- **Layout grammar.** Ledger and table first. Nights run down (Wednesday to Saturday only), the two seatings across,
  seats as tally marks, a price and rules column in the margin. Booking form opens in place as a ledger entry. Mobile:
  one block per night with two seating lines, no horizontal scroll.
- **Palette `.rr-p-res`.** sage paper bg `#dde5d6`; navy ink `#12213b` (12.44:1); muted `#4d5a52` (5.60:1); margin red
  `#a3201a` (5.85:1); ruled lines `#b6c4ae` (decorative).
- **Typography.** Literata (already vendored): title at 88 px weight 800, opsz 72; dates 28 px,
  `tabular-nums lining-nums`; column heads 12 px small caps tracked 0.08em; form labels 13 px. Body Alegreya 17.
- **Signature: the tally ledger.** Each seating cell shows 22 seats as tally marks: taken seats as groups of five (four
  strokes and a diagonal), so 22 is four groups and two strokes; free seats are blank ruled space; the number "14 left"
  is printed too. Marks come from the availability API (`getRebarAvailabilityApi`). Choosing a row draws a pen underline
  across it (`stroke-dashoffset`, 300 ms) and opens the entry in place: night (prefilled), guests (1 to `MAX_PARTY_SIZE`
  6), seating, name, email, allergies. Full cells read "Full" struck through and are disabled (state in text and struck
  line, not colour). Above the table, an instrument line: "Next window opens in 6 d 14 h" computed in Europe/Stockholm
  from the first-of-month 09:00 CET rule in `booking.ts`; before it opens the future month's nights are listed greyed
  with "Opens 1 January 09:00". "Mine" bookings (signed in) appear as lines stamped BOOKED with a cancel control
  (DELETE). Errors from `already-booked` and `full` are said in words next to the line. Data: the availability map,
  `SERVICE_DAYS`, `SEATINGS`, `COVERS_PER_SEATING`, `MAX_PARTY_SIZE`, `RESTAURANT_TZ`, prices.
- **Motion character.** A pen: one 300 ms stroke when a line is chosen, nothing else.
- **Still path.** The underline is drawn instantly; everything else is static.
- **Assets.** Literata (OFL-1.1, already vendored: add the page to its "Loaded by" comment in the generator). Tally mark
  SVGs original.
- **Must keep.** The whole booking flow (form, validation, availability, mine, cancel, auth state), the
  nights/seatings/at table/wine/juice/telephone facts, "Bookings open on the first of each month at 09:00 CET, for the
  month after next", "Per guest · nine courses" price, "For more than six, or to take the whole room, write to us"
  mailto, the five house rules, field labels and error copy.
- **Param variation.** n/a.
- **Cost.** About 4 KB added JS over `BookingForm`, no images, Literata Latin already cached by other routes if shared.

### 3.10 Visit `/rebar-rutabaga/visit`

- **Concept.** A sign on the weighbridge: the address, the hours and the door, as wayfinding.
- **Layout grammar.** Poster and signage: a modular board of rectangular panels edge to edge, one oversized address,
  arrows and drawn pictograms. Panels are plain colour fields without borders or radii, not cards.
- **Palette `.rr-p-visit`.** safety yellow bg `#f2c10f`; ink black `#111111` (11.16:1); inverse panels black with yellow
  text `#f2c10f` on `#111111` (11.16:1). Two colours only.
- **Typography.** Barlow Condensed 700 uppercase: "VERKSTADSGATAN 4" at `clamp(72px, 15.5vw, 224px)` / 0.82 (broken
  "VERKSTADS-GATAN 4" below 520 px), panel heads 48 px, status sign 96 px; body Alegreya 19/1.5.
- **Signature: the lit sign and the route.** The live status sign at the top: "OPEN NOW, SECOND SEATING 20:45", "DOORS
  17:15", "CLOSED TODAY: TUESDAYS ARE PRIVATE DINING", computed in Europe/Stockholm from the doors times (17:15 and
  20:30 Wed-Sat) and the closures in the copy (Sun-Tue, all of July, the week of midsummer, 22 Dec-7 Jan);
  `lib/rebar-rutabaga/hours.ts` with a unit test; text-first so it is never colour alone. The street diagram below is a
  bold you-are-here map (block, Verkstadsgatan, side street, weighbridge apron, four parking spaces, door) with chevron
  arrows marching along the route from the side street to the door (CSS `stroke-dashoffset` 2 s linear loop; off when
  reduced, hidden, off screen or after 12 s). Pictogram grid for Access (step-free, weighbridge), What to wear (coat),
  The light (lamp), When we are closed (calendar): drawn on a 24 px grid, 3 px stroke, each with a text label and
  `aria-hidden` glyph.
- **Motion character.** Signage: marching arrows, blinking never; the status sign changes text only.
- **Still path.** Arrows static as full chevrons; status sign shows the computed text on load only.
- **Assets.** Barlow Condensed (Fontsource, OFL-1.1). Pictograms and the street diagram are original (record rows).
  Reference: Aicher and Swedish signs (look).
- **Must keep.** The page title and lede, the plan with its text alternative, address, doors, taxi (about 14 minutes
  from Centralstationen), parking (four spaces on the apron), telephone, access, dress, light, closed notes, "Doors at
  quarter past five. The bath is already cold."
- **Param variation.** n/a.
- **Cost.** Barlow Condensed about 30 KB, no images, about 3 KB JS.

### 3.11 404 and error (chrome palette)

Concept: a pearl has rolled off the end of the bar. Grammar: one centred glyph on a vast ground (the only centred
composition on the site, because it is a dead end). Palette `.rr-chrome`. Type Alegreya 56 px and DM Mono. Signature:
the mark with the pearl rolling 600 ms and stopping at the bar's end, still afterwards. Still: the pearl is at rest.
Keep: not-found copy, links, error `reset()`. Cost: 1 KB.

## 4. How the pages differ (the contact-sheet test)

| Page           | Ground                 | Skeleton                    | Display face                      | Signature                     |
| -------------- | ---------------------- | --------------------------- | --------------------------------- | ----------------------------- |
| Index          | black `#0b0907`        | scene poster                | Instrument Serif                  | candle-lit panorama           |
| Menu           | white `#f3f3ef`        | measuring plate and ledger  | Martian Mono                      | 1:1 calibration plate         |
| Course x9      | nine dark food colours | sticky specimen and sheet   | Bricolage Grotesque (axes = data) | sphere and bite               |
| Kitchen        | stainless and paper    | ticket column               | DotGothic16                       | printing docket, clock, map   |
| Cellar         | bottle green           | vertical section            | Gloock                            | depth gauge                   |
| House          | concrete grey          | horizontal scroller         | Familjen Grotesk                  | crane trolley, swinging loads |
| Rooms          | cyanotype blue         | plan sheet                  | Josefin Sans                      | measured drawing              |
| Private dining | linen                  | split tablescape and letter | DM Serif Display                  | self-laying table             |
| Reservations   | sage ledger            | ruled table                 | Literata                          | tally marks                   |
| Visit          | safety yellow          | signage panels              | Barlow Condensed                  | live sign and route           |

No ground, face, skeleton or signature repeats. With the nav hidden: a candle-lit hall; a white ruler plate; a coloured
sphere on a plinth; a paper ticket on steel; a gauge down a green wall; a grey rail with hanging years; a blue drawing;
linen with a table; a ruled green book; a yellow sign.

## 5. Implementation order

- **Chunk 1: foundation, Index, Menu, Course, Reservations.** Foundation: `.rr-chrome` and the `.rr-p-*` palette
  mechanism (`lib/rebar-rutabaga/theme.ts`, `pages.ts`), new `Nav`, menu overlay, footer, the pearl-wipe transition, 404
  and error, the mark SVG, the wordmark, font split in `scripts/gen-self-hosted-fonts.ts` (chrome faces in the layout,
  per-page font CSS in each route's `head()`), the `public/images/rebar-rutabaga/CREDITS.md` record, per-page CSS files,
  delete `ornament.tsx`, curtain, velvet css as templates move over. Then Index (panorama + static fallback), Menu
  (plate), Course (specimen, `COURSE_THEME`, `bathSec`), Reservations (ledger on the existing API and `BookingForm`
  logic). Routes: `/rebar-rutabaga`, `/rebar-rutabaga/menu`, `/rebar-rutabaga/menu/$course`,
  `/rebar-rutabaga/reservations`.
- **Chunk 2: Kitchen, Cellar, House, Rooms, Private dining.** Routes: `/rebar-rutabaga/kitchen`, `/cellar`, `/house`,
  `/rooms`, `/private-dining`. Includes the Sweden outline generation, the two Poly Haven images for the cellar, three
  for the house, plan geometry, tablescape.
- **Chunk 3: Visit and the sweep.** Route: `/rebar-rutabaga/visit` (with `hours.ts` and its test). Then: remove
  `MenuGlobe.tsx`, `fx.tsx`, `ornament.tsx` and the old stylesheet, `pnpm i18n:extract`, OG static cards check,
  `pnpm check:consistency`, contact sheet at 1280 and 390 in all pages, Arabic check, iOS Safari bars check where the
  full-bleed panorama and the yellow page reach the edges.

## 6. Risks

- **Budgets.** Index adds about 330 KB of images and the panorama texture upload (4096 x 2048 RGBA is 32 MB of GPU
  memory; use 2048 x 1024 on `lowEnd` and on `devicePixelRatio ≥ 3` phones). Everything heavy is in lazy route chunks.
  Entry bundle falls (stylesheet and MenuGlobe leave it). Check `scripts/check-bundle-budget.ts`,
  `performance-guardrails.test.ts` and `image-manifest-entry-cost.test.ts`; images go through `pnpm images:variants`.
- **WebGL.** Index only, one context. Handle `webglcontextlost`; fall back to the static crop; clamp DPR 1.5; no loop
  when hidden, off screen or idle. Measure frame time on a phone and state it in the PR.
- **Motion and a11y.** Scroll-jacking is limited to House on desktop with a native-scroller fallback below 900 px and a
  vertical still path. Pendulum, flicker, drift, marching arrows, print effect, pen stroke and the pearl wipe all have
  still paths and stop loops (`raf-loop-allowlist.test.ts`: each new loop has a stop condition). The panorama needs a
  keyboard path (arrow keys) and a text alternative. `Bite` is a button with `aria-pressed`; the vernier is a native
  `range`. Status sign text is never colour alone.
- **Contrast.** Text over the panorama sits on a flat scrim (measured worst pixel). Muted text on every ground is 5.58:1
  or better (computed above). Oxide on concrete is used as text only at `#6f270b` (5.21:1). Vermilion text only at
  `#b52f15`; `#cf3a1d` is for shapes. Yellow page: ink only.
- **i18n.** Every string through `t()` with literal keys, new keys for changed wording (`copy.ts` keeps its explicit-key
  switch rule), then `pnpm i18n:extract`. Arabic: logical properties; the scroller (House) and the ruler (Menu) mirror
  their direction; digits and DM Mono readouts stay LTR in `bdi`. Josefin Sans, DotGothic16, Gloock, Familjen,
  Instrument Serif, Martian Mono and Barlow Condensed lack Arabic: fallback to a system serif or sans with the same
  metrics set in `font-family` fallback stacks and `size-adjust`; wide Martian Mono at width 112 will not exist in
  fallback, so test the menu plate in Arabic, German and Swedish (long words in Barlow Condensed at 15vw).
- **Fonts.** Ten faces in total but loaded per route with `font-display: optional` and one Latin preload each; the
  chrome loads only Alegreya and the ampersand subset. Check no face is already used by another venture (confirmed:
  Instrument Serif, Martian Mono, Bricolage Grotesque, DotGothic16, Gloock, Familjen Grotesk, Josefin Sans, DM Serif
  Display, Barlow Condensed are not in `app/fonts`; Fraunces is taken by `adaptive-intelligence`, Playfair, Cormorant,
  Bodoni and others are taken, and are avoided). Literata and Alegreya are vendored. Each OFL licence text goes beside
  its files. Fontsource package names verified on npm on 2026-12-07 (all OFL-1.1); read the licence file in each package
  on the day.
- **Assets.** All photographic assets are Poly Haven CC0 (shelf: `ship`); the page for each item must be read on the day
  (SR5) and its API credit request honoured in `CREDITS.md`. `public/images/rebar-rutabaga` has five older files with no
  record (baseline): the new record must name them as unchecked. Poly Haven HDRI downloads are large (tens of MB):
  process offline, commit only the AVIF/WebP outputs. None of the photographs is of Göteborg and the captions say so.
- **Shared registry files.** `app/routeTree.gen.ts` regenerates (no new routes). `lib/og/static-cards.ts` and
  `static-card-index.ts` already carry the section card, unchanged. `lib/i18n/config.ts` namespace `c-rebar-rutabaga`
  unchanged. `scripts/gen-self-hosted-fonts.ts` gains seven entries and its per-site "Loaded by" comments (both an
  `app/fonts/*.css` regeneration and the vendor folder grow). `eslint-local-rules/design-scope.js` `PALETTE_BASELINE`
  lists `lib/rebar-rutabaga/theme.ts` if the lint needs it. `lib/rebar-rutabaga/menu.ts` gains `bathSec` (tests in
  `components/rebar-rutabaga/__tests__` updated). The globe code in `lib/globe.ts` stays for other users.
- **Tone.** The baroque ornament goes; the nine-sphere concept, the spherification copy and the foundry story stay
  verbatim where possible. Wordmark keeps its blackletter ampersand so the site is still recognisable.
- **Honesty.** The producers' map uses the distances in the data and real bearings from named places; the Norrbotten
  cloudberry family's location is withheld, so that dot is placed at the region's centroid and labelled "location
  withheld" in the legend.
